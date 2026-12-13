// On Windows, Vitest finds no tests when the folder was opened as d: instead of D:, which some
// editors do. This starts it from the real path.
import { realpathSync } from "node:fs";
import { pathToFileURL } from "node:url";

process.chdir(realpathSync.native(import.meta.dirname));
await import(pathToFileURL(realpathSync.native("node_modules/vitest/vitest.mjs")).href);
