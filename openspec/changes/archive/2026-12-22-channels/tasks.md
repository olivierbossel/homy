## 1. Server
- [x] 1.1 Migration `0014_channels.sql`
- [x] 1.2 `homy-core::channels`: settings, link codes, links, shared message handler, formatting
- [x] 1.3 Telegram client + poller supervisor
- [x] 1.4 WhatsApp client + webhook (verify, signature)
- [x] 1.5 Routes: settings, codes, links, webhook

## 2. App
- [x] 2.1 Settings → Channels (admin config, member linking), strings EN/FR

## 3. Tests
- [x] 3.1 Handler: link, unknown chat, expired code, text → assistant, file → inbox (fake Ollama)
- [x] 3.2 Telegram poller against a fake Bot API; WhatsApp challenge, signature, message flow
