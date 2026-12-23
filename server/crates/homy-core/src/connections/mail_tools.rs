//! The assistant's mail tools, over the member's own connected accounts and within the access
//! each one gives: `mail_search` and `mail_read` (read), `mail_draft` (draft), `mail_send` (send,
//! which only prepares the message: the member confirms it).

use super::{
    MailAccess,
    mail::{self, Account, Outgoing},
    outbox,
};
use crate::{
    Error, Result,
    assistant::{ToolCtx, obj, spec},
    inbox::{self, Incoming},
    mailboxes::imap,
};
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Messages returned by a search, by default and at most.
const DEFAULT_RESULTS: usize = 10;
const MAX_RESULTS: usize = 20;
/// Characters of text in a search result and in a message read.
const SNIPPET: usize = 200;
const FULL_TEXT: usize = 20_000;
/// Biggest attachment saved to the inbox.
const MAX_ATTACHMENT: usize = 25 * 1024 * 1024;

pub fn is_mail_tool(name: &str) -> bool {
    matches!(
        name,
        "mail_search" | "mail_read" | "mail_draft" | "mail_send"
    )
}

/// The access a tool needs.
fn needs(name: &str) -> MailAccess {
    match name {
        "mail_draft" => MailAccess::Draft,
        "mail_send" => MailAccess::Send,
        _ => MailAccess::Read,
    }
}

async fn accounts(ctx: &ToolCtx<'_>) -> Result<Vec<Account>> {
    mail::accounts(ctx.db, ctx.household_id, ctx.user_id, ctx.can_write).await
}

/// The mail tools this member's assistant has: none without a mail account that allows it.
pub async fn tools(ctx: &ToolCtx<'_>) -> Result<Vec<ToolSpec>> {
    if ctx.mail.is_none() {
        return Ok(vec![]);
    }
    let accounts = accounts(ctx).await?;
    let Some(best) = accounts.iter().map(|a| a.access).max() else {
        return Ok(vec![]);
    };
    let names: Vec<&str> = accounts.iter().map(|a| a.address.as_str()).collect();
    let account = json!({
        "type": "string",
        "description": format!("The account to use, one of: {}. Leave out to use the first that allows it.", names.join(", "))
    });
    let mut out = vec![
        spec(
            "mail_search",
            "Search the member's inbox, live on their mail account(s), newest first. All \
             criteria are optional and combine; each result has an id for mail_read, the sender, \
             subject, date, a snippet and attachment names. Nothing is marked read.",
            obj(
                json!({
                    "text": {"type": "string", "description": "Words anywhere in the message"},
                    "from": {"type": "string", "description": "Sender name or address"},
                    "subject": {"type": "string"},
                    "since": {"type": "string", "description": "YYYY-MM-DD"},
                    "unread": {"type": "boolean"},
                    "limit": {"type": "integer", "description": "1 to 20, default 10"},
                    "account": account
                }),
                &[],
            ),
        ),
        spec(
            "mail_read",
            "Read one message found by mail_search: recipients, full text and attachment names. \
             With save_attachments, its PDFs and images go to the member's inbox to be filed.",
            obj(
                json!({
                    "id": {"type": "string"},
                    "save_attachments": {"type": "boolean"}
                }),
                &["id"],
            ),
        ),
    ];
    let message = json!({
        "to": {"type": "array", "items": {"type": "string"}, "description": "Addresses; for a reply, defaults to the sender"},
        "cc": {"type": "array", "items": {"type": "string"}},
        "subject": {"type": "string", "description": "For a reply, defaults to Re: and the subject"},
        "body": {"type": "string", "description": "Plain text, signed as the member"},
        "reply_to": {"type": "string", "description": "The id of the message this answers"},
        "account": account
    });
    if best >= MailAccess::Draft {
        out.push(spec(
            "mail_draft",
            "Save a message as a draft in the account's Drafts folder, for the member to review \
             and send from their mail app.",
            obj(message.clone(), &["body"]),
        ));
    }
    if best >= MailAccess::Send {
        out.push(spec(
            "mail_send",
            "Prepare a message to send. It is NOT sent: the member must confirm it in the Homy \
             app (assistant panel) or by answering yes in their chat, within an hour. Show them \
             the recipients and text, and say it waits for their confirmation.",
            obj(message, &["body"]),
        ));
    }
    Ok(out)
}

/// The account for an action: the one named, else the first that allows it.
fn pick<'a>(accounts: &'a [Account], named: Option<&str>, need: MailAccess) -> Result<&'a Account> {
    let found = match named.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => accounts
            .iter()
            .find(|a| a.address.eq_ignore_ascii_case(n))
            .ok_or_else(|| Error::validation(format!("no connected mail account {n}")))?,
        None => accounts
            .iter()
            .find(|a| a.access >= need)
            .ok_or_else(|| denied(need))?,
    };
    if found.access < need {
        return Err(denied(need));
    }
    Ok(found)
}

fn denied(need: MailAccess) -> Error {
    Error::Forbidden(match need {
        MailAccess::Draft => "the member's settings don't let the assistant write drafts in this \
                              account"
            .into(),
        MailAccess::Send => "the member's settings don't let the assistant send mail from this \
                             account"
            .into(),
        _ => "the member's settings don't let the assistant read this account".into(),
    })
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    if ctx.mail.is_none() {
        return Err(Error::validation(format!("unknown tool: {name}")));
    }
    let accounts = accounts(ctx).await?;
    if !accounts.iter().any(|a| a.access >= needs(name)) {
        return Err(denied(needs(name)));
    }
    match name {
        "mail_search" => search(ctx, &accounts, input).await,
        "mail_read" => read(ctx, &accounts, input).await,
        "mail_draft" | "mail_send" => write(ctx, &accounts, name, input).await,
        _ => Err(Error::validation(format!("unknown tool: {name}"))),
    }
}

fn parse<T: for<'de> Deserialize<'de>>(input: Value) -> Result<T> {
    serde_json::from_value(input).map_err(|e| Error::validation(e.to_string()))
}

#[derive(Deserialize)]
struct SearchIn {
    text: Option<String>,
    from: Option<String>,
    subject: Option<String>,
    since: Option<chrono::NaiveDate>,
    #[serde(default)]
    unread: bool,
    limit: Option<usize>,
    account: Option<String>,
}

async fn search(ctx: &ToolCtx<'_>, accounts: &[Account], input: Value) -> Result<Value> {
    let i: SearchIn = parse(input)?;
    let env = ctx.mail.as_ref().expect("checked");
    let limit = i.limit.unwrap_or(DEFAULT_RESULTS).clamp(1, MAX_RESULTS);
    let query = imap::Search {
        text: i.text,
        from: i.from,
        subject: i.subject,
        since: i.since,
        unread: i.unread,
    };
    let chosen: Vec<&Account> = match i.account.as_deref() {
        Some(n) => vec![pick(accounts, Some(n), MailAccess::Read)?],
        None => accounts.iter().collect(),
    };
    let mut found = Vec::new();
    let mut errors = Vec::new();
    for acc in chosen {
        match search_one(ctx, env, acc, &query, limit).await {
            Ok(mut r) => found.append(&mut r),
            Err(e) => errors.push(format!("{}: {e}", acc.address)),
        }
    }
    if found.is_empty() && !errors.is_empty() {
        return Err(Error::Unavailable(errors.join("; ")));
    }
    found.sort_by_key(|m| std::cmp::Reverse(m.date));
    found.truncate(limit);
    let mut out = json!({ "messages": found });
    if !errors.is_empty() {
        out["unreachable"] = json!(errors);
    }
    Ok(out)
}

async fn search_one(
    ctx: &ToolCtx<'_>,
    env: &crate::assistant::MailEnv<'_>,
    acc: &Account,
    query: &imap::Search,
    limit: usize,
) -> Result<Vec<mail::Read>> {
    let mut session = mail::open(ctx.db, env.providers, env.stores.key(), acc).await?;
    let result = async {
        imap::select(&mut session, "INBOX")
            .await
            .map_err(Error::Unavailable)?;
        let uids = imap::search(&mut session, query)
            .await
            .map_err(Error::Unavailable)?;
        let mut out = Vec::new();
        for uid in uids.into_iter().take(limit) {
            if let Some(raw) = imap::fetch(&mut session, uid)
                .await
                .map_err(Error::Unavailable)?
                && let Some(r) = mail::read(acc.id, &acc.address, uid, &raw, SNIPPET)
            {
                out.push(r);
            }
        }
        Ok(out)
    }
    .await;
    imap::logout(session).await;
    result
}

/// One message of an account the member's assistant may read, raw.
async fn fetch(
    ctx: &ToolCtx<'_>,
    accounts: &[Account],
    id: &str,
) -> Result<(Account, u32, Vec<u8>)> {
    let env = ctx.mail.as_ref().expect("checked");
    let (conn, uid) = mail::parse_id(id)?;
    let acc = accounts
        .iter()
        .find(|a| a.id == conn)
        .ok_or_else(|| Error::not_found("message"))?;
    let mut session = mail::open(ctx.db, env.providers, env.stores.key(), acc).await?;
    let raw = async {
        imap::select(&mut session, "INBOX")
            .await
            .map_err(Error::Unavailable)?;
        imap::fetch(&mut session, uid)
            .await
            .map_err(Error::Unavailable)
    }
    .await;
    imap::logout(session).await;
    let raw = raw?.ok_or_else(|| Error::not_found("message"))?;
    Ok((acc.clone(), uid, raw))
}

#[derive(Deserialize)]
struct ReadIn {
    id: String,
    #[serde(default)]
    save_attachments: bool,
}

async fn read(ctx: &ToolCtx<'_>, accounts: &[Account], input: Value) -> Result<Value> {
    let i: ReadIn = parse(input)?;
    if i.save_attachments && !ctx.can_write {
        return Err(Error::Forbidden(
            "the assistant can only look things up for this member".into(),
        ));
    }
    let (acc, uid, raw) = fetch(ctx, accounts, &i.id).await?;
    let msg = mail::read(acc.id, &acc.address, uid, &raw, FULL_TEXT)
        .ok_or_else(|| Error::validation("this message can't be read"))?;
    let mut out = json!(msg);
    if i.save_attachments {
        let env = ctx.mail.as_ref().expect("checked");
        let parsed = crate::mailboxes::parse(&raw, MAX_ATTACHMENT)
            .ok_or_else(|| Error::validation("this message can't be read"))?;
        let note: String = format!("Email from {}: {}", parsed.sender, parsed.subject)
            .chars()
            .take(500)
            .collect();
        let mut saved = Vec::new();
        for a in parsed
            .attachments
            .iter()
            .filter(|a| a.mime == "application/pdf" || a.mime.starts_with("image/"))
        {
            let item = inbox::receive(
                ctx.db,
                env.stores,
                ctx.household_id,
                ctx.user_id,
                Incoming {
                    filename: a.filename.clone(),
                    mime: Some(a.mime.clone()),
                    bytes: a.bytes.clone(),
                    source: "email".into(),
                    note: note.clone(),
                },
            )
            .await?;
            saved.push(json!({"inbox_item_id": item.id, "filename": a.filename}));
        }
        out["saved_to_inbox"] = json!(saved);
    }
    Ok(out)
}

#[derive(Deserialize)]
struct WriteIn {
    #[serde(default)]
    to: Vec<String>,
    #[serde(default)]
    cc: Vec<String>,
    subject: Option<String>,
    body: String,
    reply_to: Option<String>,
    account: Option<String>,
}

async fn write(ctx: &ToolCtx<'_>, accounts: &[Account], name: &str, input: Value) -> Result<Value> {
    let need = needs(name);
    let i: WriteIn = parse(input)?;
    let env = ctx.mail.as_ref().expect("checked");
    // A reply is written from the account it came to, unless another is named.
    let original = match i.reply_to.as_deref() {
        Some(id) => {
            let (acc, uid, raw) = fetch(ctx, accounts, id).await?;
            Some((
                acc.clone(),
                mail::read(acc.id, &acc.address, uid, &raw, SNIPPET),
            ))
        }
        None => None,
    };
    let named = i
        .account
        .as_deref()
        .or(original.as_ref().map(|(a, _)| a.address.as_str()));
    let acc = pick(accounts, named, need)?;
    let original = original.and_then(|(_, r)| r);
    let to = if i.to.is_empty() {
        original
            .as_ref()
            .and_then(|o| o.reply_address.clone())
            .into_iter()
            .collect()
    } else {
        i.to
    };
    let subject = match (i.subject, &original) {
        (Some(s), _) if !s.trim().is_empty() => s.trim().to_string(),
        (_, Some(o)) if o.subject.to_lowercase().starts_with("re:") => o.subject.clone(),
        (_, Some(o)) => format!("Re: {}", o.subject),
        _ => String::new(),
    };
    let references = original.as_ref().and_then(|o| {
        let mut refs = o.references.clone();
        refs.extend(o.message_id.clone());
        (!refs.is_empty()).then(|| refs.join(" "))
    });
    let msg = Outgoing {
        from: acc.address.clone(),
        to,
        cc: i.cc,
        subject,
        body: i.body,
        in_reply_to: original.as_ref().and_then(|o| o.message_id.clone()),
        references,
    };
    if name == "mail_send" {
        let p = outbox::create(ctx.db, ctx.household_id, ctx.user_id, acc, &msg).await?;
        return Ok(json!({
            "status": "waiting_for_confirmation",
            "pending_id": p.id,
            "account": p.account,
            "to": p.to,
            "cc": p.cc,
            "subject": p.subject,
            "expires_at": p.expires_at,
            "note": "Not sent yet. Ask the member to check it and confirm: Send in the Homy \
                     assistant panel, or answer yes in this chat (no to cancel). It expires in an \
                     hour."
        }));
    }
    let raw = msg.build()?.formatted();
    let mut session = mail::open(ctx.db, env.providers, env.stores.key(), acc).await?;
    let saved = async {
        let folder = imap::special_folder(&mut session, true, &["Drafts", "Draft", "Brouillons"])
            .await
            .map_err(Error::Unavailable)?
            .unwrap_or_else(|| "Drafts".into());
        imap::append(&mut session, &folder, Some("(\\Draft \\Seen)"), &raw)
            .await
            .map_err(Error::Unavailable)?;
        Ok::<_, Error>(folder)
    }
    .await;
    imap::logout(session).await;
    let folder = saved?;
    Ok(json!({
        "saved": true,
        "account": acc.address,
        "folder": folder,
        "to": msg.to,
        "subject": msg.subject,
        "note": "Saved as a draft: the member reviews and sends it from their mail app."
    }))
}
