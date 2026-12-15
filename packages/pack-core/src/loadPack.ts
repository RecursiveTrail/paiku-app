import fs from "node:fs/promises";
import path from "node:path";
import { parseNoteMarkdown } from "./parse.js";
import { META_DIR, type Note } from "./types.js";

export const SHELVES_DIR = "shelves";
export const SKILLS_DIR = "skills";
export const INDEX_FILE = "INDEX.md";

const RESERVED = new Set([META_DIR, SKILLS_DIR, SHELVES_DIR]);

function isIndexName(name: string): boolean {
  return name.toLowerCase() === "index" || name.toLowerCase() === "index.md";
}

function isSkippedDir(name: string): boolean {
  return name.startsWith(".") || RESERVED.has(name) || isIndexName(name);
}

export type LoadedPack = {
  notes: Note[];
  shelfDirs: string[];
  errors: string[];
};

async function loadNotesFromShelfDir(
  shelfPath: string,
  relPrefix: string,
  notes: Note[],
  errors: string[]
): Promise<void> {
  let files: string[];
  try {
    files = await fs.readdir(shelfPath);
  } catch (e) {
    errors.push(`${relPrefix}: ${(e as Error).message}`);
    return;
  }
  for (const file of files) {
    // Skip AppleDouble / resource-fork junk and INDEX TOC files.
    if (!file.endsWith(".md") || file.startsWith("._") || isIndexName(file)) continue;
    const abs = path.join(shelfPath, file);
    try {
      const st = await fs.stat(abs);
      if (!st.isFile()) continue;
      const rel = `${relPrefix}/${file}`;
      const md = await fs.readFile(abs, "utf8");
      notes.push(parseNoteMarkdown(md, rel));
    } catch (e) {
      errors.push(`${relPrefix}/${file}: ${(e as Error).message}`);
    }
  }
}

/** Immediate top-level shelf directory names (legacy layout), excluding reserved dirs. */
export async function listShelfDirs(packDir: string): Promise<string[]> {
  const entries = await fs.readdir(packDir);
  const shelves: string[] = [];
  for (const name of entries) {
    if (isSkippedDir(name)) continue;
    const shelfPath = path.join(packDir, name);
    try {
      const st = await fs.stat(shelfPath);
      if (st.isDirectory()) shelves.push(name);
    } catch {
      // Skip unreadable entries; loadPackFromDir records those errors.
    }
  }
  return shelves.sort();
}

/**
 * Dual-read pack notes:
 * 1. Legacy top-level `<shelf>/<note>.md`
 * 2. Flat `shelves/<shelf>/<note>.md`
 * 3. Nested `shelves/<owner>/<topic>/<note>.md` (shelf id `owner/topic`)
 * `INDEX.md` is never a shelf. Empty on-disk shelf dirs are included in `shelfDirs`.
 */
export async function loadPackFromDir(packDir: string): Promise<LoadedPack> {
  const notes: Note[] = [];
  const errors: string[] = [];
  const shelfDirSet = new Set<string>();
  let entries: string[];
  try {
    entries = await fs.readdir(packDir);
  } catch (e) {
    throw new Error(
      `Pack path missing or unreadable: ${packDir} (${(e as Error).message})`
    );
  }

  for (const name of entries) {
    if (isSkippedDir(name)) continue;
    const shelfPath = path.join(packDir, name);
    try {
      const st = await fs.stat(shelfPath);
      if (!st.isDirectory()) continue;
      shelfDirSet.add(name);
      await loadNotesFromShelfDir(shelfPath, name, notes, errors);
    } catch (e) {
      errors.push(`${name}: ${(e as Error).message}`);
    }
  }

  const shelvesRoot = path.join(packDir, SHELVES_DIR);
  try {
    const st = await fs.stat(shelvesRoot);
    if (st.isDirectory()) {
      const shelfEntries = await fs.readdir(shelvesRoot);
      for (const name of shelfEntries) {
        if (isSkippedDir(name)) continue;
        const shelfPath = path.join(shelvesRoot, name);
        try {
          const entrySt = await fs.stat(shelfPath);
          if (!entrySt.isDirectory()) continue;
          shelfDirSet.add(name);
          const relPrefix = `${SHELVES_DIR}/${name}`;
          await loadNotesFromShelfDir(shelfPath, relPrefix, notes, errors);

          const nestedEntries = await fs.readdir(shelfPath);
          for (const topic of nestedEntries) {
            if (isSkippedDir(topic)) continue;
            const topicPath = path.join(shelfPath, topic);
            try {
              const topicSt = await fs.stat(topicPath);
              if (!topicSt.isDirectory()) continue;
              const nestedId = `${name}/${topic}`;
              shelfDirSet.add(nestedId);
              await loadNotesFromShelfDir(
                topicPath,
                `${SHELVES_DIR}/${name}/${topic}`,
                notes,
                errors
              );
            } catch (e) {
              errors.push(`${name}/${topic}: ${(e as Error).message}`);
            }
          }
        } catch (e) {
          errors.push(`${SHELVES_DIR}/${name}: ${(e as Error).message}`);
        }
      }
    }
  } catch {
    // No shelves/ directory — legacy-only pack is fine.
  }

  // Prefer shelves/ path when the same note id appears twice (last write wins in array;
  // rebuild unique by id preferring shelves/ prefix).
  const byId = new Map<string, Note>();
  for (const note of notes) {
    const existing = byId.get(note.id);
    if (!existing) {
      byId.set(note.id, note);
      continue;
    }
    const preferNew = note.path.startsWith(`${SHELVES_DIR}/`);
    const preferOld = existing.path.startsWith(`${SHELVES_DIR}/`);
    if (preferNew || !preferOld) {
      byId.set(note.id, note);
    }
  }
  const deduped = [...byId.values()];
  const shelfDirs = [...shelfDirSet].sort();
  return { notes: deduped, shelfDirs, errors };
}

export function listShelves(notes: Note[], shelfDirs?: string[]): string[] {
  return [
    ...new Set([...notes.map((n) => n.shelf), ...(shelfDirs ?? [])]),
  ].sort();
}
