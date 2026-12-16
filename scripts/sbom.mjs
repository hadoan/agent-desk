// Run from the repository root after the locked Windows inventory and build.
// Keep attribution as reported. Do not silently interpret legacy license syntax.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = "target/release";
const { repository } = JSON.parse(readFileSync("package.json", "utf8"));
const { version, productName, bundle } = JSON.parse(
  readFileSync("apps/desktop/src-tauri/tauri.conf.json", "utf8"),
);
if (productName !== "Agent Desk" || !/^\d+\.\d+\.\d+$/.test(version))
  throw new Error("Check release metadata");
const rows = readFileSync("docs/dependencies.tsv", "utf8")
  .trimEnd()
  .split(/\r?\n/);
if (rows.shift() !== "source\tname\tversion\tlicense")
  throw new Error("Unexpected inventory columns");

const seen = new Set();
const packages = rows.map((row) => {
  const [source, id, revision, license, extra] = row.split("\t");
  if (
    !["npm", "cargo"].includes(source) ||
    !id ||
    !revision ||
    !license ||
    extra !== undefined
  )
    throw new Error("Invalid inventory record");
  const parts = id.split("/");
  if (parts.length > 1 && (source !== "npm" || !/^@[\w.-]+\/[\w.-]+$/.test(id)))
    throw new Error("Unexpected package namespace");
  const purl =
    "pkg:" +
    source +
    "/" +
    parts.map(encodeURIComponent).join("/") +
    "@" +
    encodeURIComponent(revision);
  if (seen.has(purl)) throw new Error("Duplicate package URL");
  seen.add(purl);
  return {
    type: "library",
    "bom-ref": purl,
    ...(parts.length > 1 ? { group: parts[0] } : {}),
    name: parts.at(-1),
    version: revision,
    purl,
    properties: [{ name: "agentdesk:reported-license", value: license }],
  };
});
for (const source of ["cargo", "npm"])
  if (!packages.some((p) => p.purl.startsWith("pkg:" + source + "/")))
    throw new Error("Missing package ecosystem");

const artifacts = [
  "agentdesk-desktop.exe",
  "agentdesk.exe",
  "agentdesk-team-server.exe",
  "bundle/nsis/Agent Desk_" + version + "_x64-setup.exe",
].map((name) => {
  const bytes = readFileSync(join(root, name));
  if (bytes.length < 1024 || bytes.readUInt16LE() !== 0x5a4d)
    throw new Error("Expected a Windows executable");
  return {
    type: "file",
    "bom-ref": name,
    name,
    version,
    hashes: [
      {
        alg: "SHA-256",
        content: createHash("sha256").update(bytes).digest("hex"),
      },
    ],
  };
});

function emit(name, components, description) {
  const bom = {
    $schema: "http://cyclonedx.org/schema/bom-1.6.schema.json",
    bomFormat: "CycloneDX",
    specVersion: "1.6",
    version: 1,
    metadata: {
      component: {
        type: "application",
        name: productName,
        publisher: bundle.publisher,
        externalReferences: [
          { type: "website", url: bundle.homepage },
          { type: "vcs", url: repository.url },
        ],
        version,
        description,
      },
    },
    components,
  };
  writeFileSync(
    join(root, name + ".cdx.json"),
    JSON.stringify(bom, null, 2) + "\n",
  );
  console.log(name, components.length);
}
emit(
  "source",
  packages,
  "Windows Cargo metadata including build and test dependencies, plus frontend production packages. Flat inventory.",
);
emit(
  "artifacts",
  artifacts,
  "Local Windows x64 release files. Hashes cover complete files. Use release-test.ps1 -Inspect to verify the embedded desktop separately.",
);
