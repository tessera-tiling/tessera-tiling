// check-release-text.mjs <folder with semantic-release> <version> <log of the dry run>
// GitHub refuses a release text above 125000 characters, and the tag is public by then. So this renders
// releaseBodyTemplate before the tag, with the notes of the dry run and with a list that is too long.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [folder, version, log] = process.argv.slice(2);
const { template } = await import(pathToFileURL(resolve(folder, "node_modules/lodash-es/lodash.js")));
const github = JSON.parse(readFileSync(".releaserc.json", "utf8")).plugins.find(
  ([name]) => name === "@semantic-release/github",
);
const text = (notes) => template(github[1].releaseBodyTemplate)({ nextRelease: { version, notes } });
const notes = readFileSync(log, "utf8").split(/Release note for version [^\n]*\n/)[1];

if (!notes) throw new Error("the dry run printed no release notes");
if (!text("one short note").includes("one short note")) throw new Error("the release text lost a short list of changes");
for (const list of [notes, "x".repeat(110000), "x".repeat(257462)]) {
  const { length } = text(list);
  console.log(`changes ${list.length}, release text ${length}`);
  if (length > 125000) throw new Error(`the release text has ${length} characters, GitHub accepts 125000`);
}
