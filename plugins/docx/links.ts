// Where links lead, as Word takes it.

import { forXml } from "../shared/characters.ts";

/** Longer ones do not work in Word. */
const LONGEST = 2083;

/** Word calls a file broken that has other names of computers, or several email addresses. */
const HOST = String.raw`(\[[\da-f:.]+\]|[\w-]+(\.[\w-]+)*\.?)`;
const WEB = new RegExp(`^${HOST}$`, "i");
const MAIL = new RegExp(`^mailto:([^@,:;/?#()]+@${HOST})?([?#]|$)`, "i");

/** The address of a link to somewhere else, or an error. */
export const addressOf = (url: string) => {
  // As a browser would read it.
  const plain = forXml(url)
    .trim()
    .replace(/[\t\n\r]/g, "");
  const scheme = /^([a-z][a-z\d+.-]*):/i.exec(plain)?.[1]?.toLowerCase();
  if (/^[\\/]{2}/.test(plain)) throw new Error("link to another computer without https: in front");
  const hasHost = /^(https?|ftp):|^[^/?#]*:\/\//i.test(plain);
  const web = hasHost ? URL.parse(plain) : undefined;
  if (web === null || (web && !WEB.test(web.hostname)))
    throw new Error(`link to an address that cannot be read: ${plain.slice(0, 100)}`);
  const address = encoded(web?.href ?? (scheme ? plain : withSlashes(plain)));
  if (scheme === "mailto" && !MAIL.test(address))
    throw new Error(`link to an email address that cannot be read: ${plain.slice(7, 107)}`);
  // Else what is before the colon would be taken for a scheme.
  const start = !scheme && /^[^/?#]*:/.test(address) ? "./" : "";
  if (address.length > LONGEST)
    throw new Error(`link longer than ${LONGEST} characters, which Word cannot follow`);
  return start + address;
};

/** Browsers take a backslash in a path for a slash. */
const withSlashes = (url: string) => url.replace(/^[^?#]*/, (path) => path.replaceAll("\\", "/"));

/** Word calls a file broken if a character in an address should have been encoded. */
const encoded = (url: string) => {
  const [address = "", ...fragments] = url.toWellFormed().split("#");
  const parts = [address, ...(fragments.length ? [fragments.join("%23")] : [])];
  return parts
    .map((part) =>
      part
        .replace(/%(?![\da-f]{2})/gi, "%25")
        .replace(/[^\w\-.~:/?[\]@!$&'()*+,;=%]/gu, encodeURIComponent)
        .replace(/[[\]]/g, (bracket, at: number) =>
          /^[a-z][a-z\d+.-]*:\/\/[^/]*$/i.test(part.slice(0, at))
            ? bracket
            : encodeURIComponent(bracket),
        ),
    )
    .join("#");
};

/** A name that Word takes: at most 40 letters, digits and `_`, and like no other, whatever the case. */
export const bookmarkOf = (id: string, number: number) =>
  `heading_${number}_${id.replace(/[^a-z\d]+/gi, "_")}`.slice(0, 40);
