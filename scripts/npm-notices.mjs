import { readFileSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const web = join(dirname(fileURLToPath(import.meta.url)), "..", "web");
const lock = JSON.parse(readFileSync(join(web, "package-lock.json"), "utf8"));

const packages = Object.entries(lock.packages)
  .filter(([path, meta]) => path.startsWith("node_modules/") && !meta.dev)
  .map(([path]) => path)
  .sort();

const licenceFile = /^(licen[cs]e|notice|copying)(\..*)?$/i;
const sections = [];
const problems = [];

for (const path of packages) {
  const dir = join(web, path);
  const pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  const licence = typeof pkg.license === "string" ? pkg.license : pkg.license?.type;
  const files = readdirSync(dir)
    .filter((f) => licenceFile.test(f))
    .sort();
  if (!licence) problems.push(`${pkg.name}: no licence field`);
  if (files.length === 0) problems.push(`${pkg.name}: no licence file`);
  const texts = files.map((f) => readFileSync(join(dir, f), "utf8").replace(/\r\n/g, "\n").trim());
  const body = texts.map((t) => "```text\n" + t + "\n```").join("\n\n");
  sections.push(`### ${pkg.name} ${pkg.version}\n\nLicence: ${licence ?? "UNKNOWN"}\n\n${body}\n`);
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exitCode = 1;
} else {
  process.stdout.write(`${packages.length}\n${sections.join("\n")}`);
}
