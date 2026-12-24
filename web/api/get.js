import { put } from "@vercel/blob";
import { person } from "./_person.js";

const FILES = new Set(["Hush.dmg", "Hush-Setup.exe", "Hush-windows-x86_64.zip", "Hush-x86_64.AppImage", "Hush-aarch64.AppImage", "Hush-linux-x86_64.tar.gz", "Hush-linux-aarch64.tar.gz", "hush_amd64.deb", "hush_arm64.deb"]);

/** Sends you to the file on GitHub, and leaves one mark for you however many times you come. */
export default async function get(request, response) {
  const file = String(request.query.file);
  if (!FILES.has(file)) return response.status(404).send("There is no such file.");
  const name = process.env.VERCEL_ENV === "production" && person(request, process.env.COUNT_KEY);
  if (name) {
    // The same person writes over their own mark. A file is never kept from anyone because counting is slow or broken.
    const mark = put(`people/${name}`, "1", { access: "public", addRandomSuffix: false, allowOverwrite: true, contentType: "text/plain" });
    await Promise.race([mark.catch((e) => console.error("not counted:", e.message)), new Promise((done) => setTimeout(done, 1500))]);
  }
  response.setHeader("Cache-Control", "no-store");
  response.redirect(302, `https://github.com/saral-gupta7/hush/releases/latest/download/${file}`);
}
