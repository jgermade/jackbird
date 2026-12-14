#!/usr/bin/env node
// Runs a build by Gradle, and again when it failed because something could not be resolved: the
// repositories answer a CI runner's shared address "429" at times, or nothing, and Gradle reports it
// as a plugin or a library "not found". Three times at most, with a wait between them. A build that
// fails for anything else fails at once, with its own exit code.
// See RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md (2026-12-14).
//
//   node scripts/gradle-retry.mjs flutter build apk --release

import { spawn } from "node:child_process";

const TRIES = 3;
const WAIT_SECONDS = Number(process.env.GRADLE_RETRY_WAIT ?? 20);
// What Gradle says of a plugin or a library it could not get.
const UNRESOLVED =
  /could not resolve|could not (?:get|head) '|could not download|could not find [\w.-]+:[\w.-]+:|received status code (?:429|5\d\d)/i;

const [command, ...args] = process.argv.slice(2);
if (!command) {
  console.error("usage: node scripts/gradle-retry.mjs <command> [arguments]");
  process.exit(2);
}

/** Runs the command, its output shown as it comes. */
function run() {
  return new Promise((done) => {
    const child = spawn(command, args, { stdio: ["inherit", "pipe", "pipe"] });
    let said = "";
    for (const [from, to] of [[child.stdout, process.stdout], [child.stderr, process.stderr]]) {
      from.setEncoding("utf8");
      from.on("data", (text) => {
        said += text;
        to.write(text);
      });
    }
    child.on("error", (error) => done({ code: 127, said: String(error) }));
    child.on("close", (code) => done({ code: code ?? 1, said }));
  });
}

for (let attempt = 1; ; attempt++) {
  const { code, said } = await run();
  if (code === 127) console.error(said.slice(-500));
  if (code === 0 || attempt === TRIES || !UNRESOLVED.test(said)) {
    process.exitCode = code;
    break;
  }
  const wait = WAIT_SECONDS * attempt;
  console.log(`::warning::Gradle could not resolve something (try ${attempt} of ${TRIES}): again in ${wait} s`);
  await new Promise((go) => setTimeout(go, wait * 1000));
}
