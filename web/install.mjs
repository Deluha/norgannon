// Does what the page tells a visitor to do: installs nor, and runs it on a log.
//
// usage: node web/install.mjs      after node web/build.mjs
//
// The commands are read from the finished page. Only the address is another one: this repository as
// it is committed here, so that a change is tried before it is public. README.md and the roadmap
// give the same command, and it must be the same to the letter.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const read = (name) => readFileSync(join(root, name), 'utf8');
const ADDRESS = 'https://github.com/deluha/norgannon';

const shown = read('web/dist/index.html').match(/<pre[^>]*><code>([^<]*)<\/code>/)[1].trim().split('\n');
const [install, run] = shown;
if (shown.length !== 2 || !install.startsWith(`cargo install --git ${ADDRESS}`) || run !== 'nor your.log') {
  throw new Error(`the page shows other commands than this test knows: ${shown.join(' / ')}`);
}
for (const name of ['README.md', 'docs/ROADMAP.md']) {
  const others = read(name).match(/cargo install --git [^`\n]*/g) ?? [];
  if (!others.length || others.some((other) => other !== install)) throw new Error(`${name} says: ${others.join(' / ')}`);
}

const place = mkdtempSync(join(tmpdir(), 'nor-install-'));
try {
  const [cargo, ...words] = install.replace(ADDRESS, pathToFileURL(root).href).split(' ');
  // Somewhere else than usual, and without the slow last step of a release. Nothing else is added.
  execFileSync(cargo, [...words, '--root', place, '--debug'], { cwd: place, stdio: 'inherit' });
  copyFileSync(join(root, 'examples/auth.log'), join(place, 'your.log'));
  const [nor, ...files] = run.split(' ');
  // Two lines are missing from this log, so nor ends with exit code 1.
  let screen = '';
  try {
    screen = execFileSync(join(place, 'bin', nor), files, { cwd: place, encoding: 'utf8' });
  } catch (error) {
    if (error.status !== 1) throw error;
    screen = error.stdout;
  }
  if (!screen.startsWith('your.log  1,350 lines') || !screen.includes('\nMissing: ')) throw new Error(`nor said:\n${screen}`);
  console.log(`ok   ${install}\nok   ${run}`);
} finally {
  rmSync(place, { recursive: true, force: true });
}
