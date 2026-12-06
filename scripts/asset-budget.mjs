// Low-bandwidth asset budget (B1.12): what the first visit to each page downloads, gzipped, must
// stay under the budget, so a county office on a slow satellite or 3G link can sign in.
// Run after `npm run build`: `npm run budget`.
import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';

const BUDGET_KB = 200;
// The public welcome page carries the WebGPU terrain demo; it is not part of an officer's path.
const EXEMPT = new Set(['resources/js/pages/Welcome.tsx']);

const root = new URL('../public/build/', import.meta.url);
const manifest = JSON.parse(readFileSync(new URL('manifest.json', root), 'utf8'));
const gzipped = new Map();

function size(file) {
    if (!gzipped.has(file)) {
        gzipped.set(file, gzipSync(readFileSync(new URL(file, root))).length);
    }
    return gzipped.get(file);
}

function collect(key, files = new Set()) {
    const chunk = manifest[key];
    if (!chunk || files.has(chunk.file)) {
        return files;
    }
    files.add(chunk.file);
    for (const css of chunk.css ?? []) {
        files.add(css);
    }
    for (const imported of chunk.imports ?? []) {
        collect(imported, files);
    }
    return files;
}

const entry = 'resources/js/app.tsx';
const styles = Object.values(manifest)
    .filter((chunk) => chunk.src?.endsWith('.css'))
    .map((chunk) => chunk.file);
const pages = Object.keys(manifest).filter((key) => key.startsWith('resources/js/pages/') && !EXEMPT.has(key));

function deferred(key, initial) {
    const later = new Set();
    for (const lazy of manifest[key]?.dynamicImports ?? []) {
        for (const file of collect(lazy)) {
            if (!initial.has(file)) {
                later.add(file);
            }
        }
    }
    return [...later].reduce((total, file) => total + size(file), 0) / 1024;
}

let failed = false;
for (const page of pages.sort()) {
    const files = collect(page, collect(entry, new Set(styles)));
    const kb = [...files].reduce((total, file) => total + size(file), 0) / 1024;
    const over = kb > BUDGET_KB;
    failed ||= over;
    const later = deferred(page, files);
    const note = later > 0 ? `  (+${later.toFixed(1)} KB loaded after first paint)` : '';
    const name = page.replace('resources/js/pages/', '');
    console.log(`${over ? 'OVER' : 'ok  '} ${kb.toFixed(1).padStart(6)} KB  ${name}${note}`);
}

console.log(`Budget: ${BUDGET_KB} KB gzipped per page before first paint; lazy widgets load afterwards.`);
process.exit(failed ? 1 : 0);
