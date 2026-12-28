// A closed site: while the secret SITE_LOGIN ("name:password") is set in Cloudflare, every page and file
// asks for it, which also keeps search engines out. Without the secret the site is open.
export const onRequest: PagesFunction<{ SITE_LOGIN?: string }> = async ({ request, env, next }) => {
  if (!env.SITE_LOGIN) return next();
  if (request.headers.get("authorization") !== `Basic ${btoa(env.SITE_LOGIN)}`)
    return new Response("This site isn’t open yet.", {
      status: 401,
      headers: {
        "www-authenticate": 'Basic realm="Homy"',
        "content-type": "text/plain; charset=utf-8",
        "cache-control": "no-store",
        "x-robots-tag": "noindex, nofollow",
      },
    });
  const page = await next();
  const res = new Response(page.body, page);
  res.headers.set("x-robots-tag", "noindex, nofollow");
  return res;
};
