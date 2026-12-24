import { list } from "@vercel/blob";

/** How many people have downloaded Hush. Counted at most once an hour, and shared by everyone who looks. */
export default async function count(_, response) {
  try {
    let people = 0;
    let cursor;
    do {
      const page = await list({ prefix: "people/", limit: 1000, cursor });
      people += page.blobs.length;
      cursor = page.hasMore ? page.cursor : undefined;
    } while (cursor);
    response.setHeader("Cache-Control", "public, max-age=0, s-maxage=3600, stale-while-revalidate=86400");
    response.json({ people });
  } catch (e) {
    console.error("no count:", e.message);
    response.setHeader("Cache-Control", "public, max-age=0, s-maxage=300");
    response.status(503).json({});
  }
}
