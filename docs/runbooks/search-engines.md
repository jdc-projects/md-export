# Search engines

## Context

Has Google and Bing know the [website](../specs/operations/website.md), and shows which searches find it. Needs the owner's Google
and Microsoft accounts, and access to `jdc-projects.dev` in Cloudflare. Nothing is added to the website, and nobody who visits it is followed.

## Execution

**Google**, in [Search Console](https://search.google.com/search-console):

1. Add a property of the type "Domain" for `jdc-projects.dev`. This covers every website below it.
2. It shows a TXT record that starts with `google-site-verification=`. In Cloudflare, under DNS for `jdc-projects.dev`, add a record of the
   type TXT with the name `@` and that text. **Leave it there for good**, as Google goes on looking for it.
3. Choose "Verify" in Search Console. If it does not find the record yet, try again later: it can take a day or two.
4. Under "Sitemaps", submit `https://md-export.jdc-projects.dev/sitemap.xml`.
5. Inspect `https://md-export.jdc-projects.dev/` with the box at the top, and choose "Request indexing".

**Bing**, in [Webmaster Tools](https://www.bing.com/webmasters), whose results other search engines show too:

1. On the page "My Sites", choose "Import", and sign in with the same Google account.
2. Select the website and import it. If `https://md-export.jdc-projects.dev/` is not in the list, add it by hand instead.
3. Under "Sitemaps", submit the same sitemap if it is not there.

## Validation

- Bing shows the sitemap without errors.
- Search Console shows the sitemap with the status "Success", and as many pages as it has.
- About two weeks later, "Pages" shows the latest docs as indexed. Those of older versions and of `trunk` are "Excluded by ‘noindex’ tag",
  as they should be.
- "Performance" shows which searches find the website. What people look for and do not find is worth a page.
