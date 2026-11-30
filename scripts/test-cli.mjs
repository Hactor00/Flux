import { existsSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// The lightweight desktop excludes the developer CLI; tests use the same build's CLI.
export function cliPath(directory) {
  const installed = join(directory,"flux-cli.exe");
  return existsSync(installed) ? installed : fileURLToPath(new URL("../target/release/flux-cli.exe",import.meta.url));
}
