import { useEffect, useState } from "react";
import windowShot from "../assets/paiku-window.jpg";

const INSTALL_LATEST =
  "curl -fsSL https://raw.githubusercontent.com/RecursiveTrail/paiku-app/main/scripts/install-paiku.sh | bash";

const RELEASES_URL = "https://github.com/RecursiveTrail/paiku-app/releases";
const COFFEE_URL = "https://buymeacoffee.com/recursivetrail";

const BUNDLED_SKILLS = [
  ["p-ceo", "Takes the requirement, runs p-grill until it is solid, then splits it into features"],
  ["p-grill", "Asks until the goal, the limits, and done-when are solid"],
  ["p-pm", "Leads one feature: p-dev builds it and p-qa checks it, until that check passes"],
  ["p-dev", "Builds the feature the requirements describe"],
  ["p-qa", "Checks the feature against the requirements and blocks a false done"],
  ["p-helper", "Saves research and the notes the team should remember"],
  ["p-writing-skill", "Writes or edits a skill"],
  ["p-feature-skill", "Keeps research and decisions for one feature"],
] as const;

const SHELVES = [
  {
    id: "preferences",
    icon: "tune",
    desc: "Stores your coding style, editor habits, naming conventions, and formatting rules so you never repeat them in a fresh prompt.",
    files: "code-style.md · git-commits.md · review-checklist.md",
  },
  {
    id: "routines",
    icon: "repeat",
    desc: "Captures recurring workflows like morning triage, release checklists, and end-of-day handoffs that agents can run on cue.",
    files: "morning-triage.md · release-day.md · weekly-review.md",
  },
  {
    id: "ai-collaboration",
    icon: "hub",
    desc: "Defines boundaries and collaboration norms for the agents working in your repositories.",
    files: "guardrails.md · test-policy.md · handoff-format.md",
  },
  {
    id: "goals",
    icon: "flag",
    desc: "Keeps current milestones and active priorities visible so every agent aligns suggestions with what you are actually shipping.",
    files: "q4-roadmap.md · launch-targets.md",
  },
  {
    id: "work",
    icon: "work_outline",
    desc: "Holds architecture notes, service maps, and team decisions in plain Markdown right beside your active codebases.",
    files: "architecture.md · deploy-notes.md · incidents.md",
  },
  {
    id: "personal",
    icon: "person_outline",
    desc: "Private local notes for side projects, reading lists, and personal reminders, stored only on your machine.",
    files: "side-projects.md · reading-list.md",
  },
] as const;

const DESK_ROUTES = [
  ["terminal", "Terminal"],
  ["shelves", "Shelves"],
  ["skills", "Skills"],
  ["mcp", "MCP"],
] as const;

type DeskRoute = (typeof DESK_ROUTES)[number][0];

const TERMINAL_FILES = [
  { id: "readme", label: "README.md" },
  { id: "main", label: "src/main.ts" },
  { id: "desk", label: "src/desk.ts" },
  { id: "notes", label: "docs/notes.md" },
] as const;

const SHELF_FILES = [
  {
    id: "how-i-work",
    label: "preferences/how-i-work.md",
    title: "How I work",
    body: "Short answers, small diffs, and a check against the requirements before the work is called done.",
  },
  {
    id: "daily",
    label: "routines/daily.md",
    title: "Daily",
    body: "Morning review, then the handoff you want agents to follow.",
  },
  {
    id: "now",
    label: "goals/now.md",
    title: "Now",
    body: "The outcome you are actually shipping.",
  },
] as const;

const MAIN_TS = `export function main() {
  const desk = openDesk("paiku-app");
  desk.preview("README.md");
}
`;

const DESK_TS = `export function openDesk(folder: string) {
  return {
    folder,
    preview(file: string) {
      return file;
    },
  };
}
`;

/** Default install paths a ~/Paiku pack shows on Connect. Prompt text matches the app. */
const MCP_BINARY = "/Applications/Paiku.app/Contents/MacOS/personal-os-mcp";
const MCP_PACK = "~/Paiku";

const MCP_SETUP_PROMPT = [
  "MCP is optional. You can already read and write Paiku shelves and skills as Markdown files in the pack folder without MCP.",
  "",
  'If you want the optional Personal OS MCP add-on (keyword search / structured note tools), configure a local MCP server named "personal-os" that runs:',
  `  command: ${MCP_BINARY}`,
  `  args: ["--pack", "${MCP_PACK}"]`,
  "",
  "Use whatever MCP config your tool expects (Claude Code, Cursor CLI, Antigravity, etc.). Prefer the tool’s normal MCP setup flow over asking me to edit JSON by hand. Confirm when the server is registered.",
].join("\n");

const MCP_CURSOR_JSON = `{
  "mcpServers": {
    "personal-os": {
      "command": "${MCP_BINARY}",
      "args": [
        "--pack",
        "${MCP_PACK}"
      ]
    }
  }
}
`;

const MCP_BLURB =
  "Optional add-on. Agents can already read and write shelves and skills as files in your pack. MCP adds search and structured tools; Capture still syncs over localhost when Paiku is running.";

const HOW_FLOW = [
  {
    title: "Open a folder",
    body: "Paiku shows the file tree, a preview, and a terminal in one window.",
  },
  {
    title: "Work beside your files",
    body: "Preview Markdown and code while the shell stays next to the tree.",
  },
  {
    title: "Run your agents",
    body: "Claude Code, Cursor, Codex—or any CLI—run in the terminal on that folder.",
  },
  {
    title: "Remember what sticks",
    body: "Durable notes land in shelves. Ask an agent to follow p-helper when you want that on purpose.",
  },
] as const;

function ReadmePreview() {
  return (
    <article className="landingMd">
      <h1>paiku-app</h1>
      <p>
        Local desk for agents. Open this folder, run Claude Code or Cursor in the terminal, keep
        decisions in shelves.
      </p>
      <h2>Now</h2>
      <p>Ship the landing page. Keep the terminal light. Prefer small diffs.</p>
      <h2>Handoff</h2>
      <p>
        Before calling work done, check the requirements. Save durable facts with{" "}
        <code>p-helper</code>.
      </p>
    </article>
  );
}

function filePreview(route: DeskRoute, fileId: string) {
  if (route === "terminal" && fileId === "readme") return <ReadmePreview />;
  if (route === "terminal" && fileId === "main") {
    return <pre className="landingCode">{MAIN_TS}</pre>;
  }
  if (route === "terminal" && fileId === "desk") {
    return <pre className="landingCode">{DESK_TS}</pre>;
  }
  if (route === "terminal" && fileId === "notes") {
    return (
      <article className="landingMd">
        <h1>Notes</h1>
        <p>A short project note that opens beside the files in this folder.</p>
      </article>
    );
  }
  if (route === "shelves") {
    const note = SHELF_FILES.find((item) => item.id === fileId);
    if (!note) return null;
    return (
      <article className="landingMd">
        <h1>{note.title}</h1>
        <p>{note.body}</p>
      </article>
    );
  }
  if (route === "skills") {
    const skill = BUNDLED_SKILLS.find(([slug]) => slug === fileId);
    if (!skill) return null;
    return (
      <article className="landingMd">
        <h1>{skill[0]}</h1>
        <p>{skill[1]}</p>
      </article>
    );
  }
  return null;
}

function Icon({ name }: { name: string }) {
  return (
    <span className="landingIcon" aria-hidden="true">
      {name}
    </span>
  );
}

export function LandingPage({
  colorMode,
  onToggleColorMode,
}: {
  colorMode: "light" | "dark";
  onToggleColorMode: () => void;
}) {
  const [copied, setCopied] = useState(false);
  const [preview, setPreview] = useState<"shot" | "live">("shot");
  const [deskRoute, setDeskRoute] = useState<DeskRoute>("terminal");
  const [openFileId, setOpenFileId] = useState<string | null>(null);
  const [deskCopied, setDeskCopied] = useState<null | "prompt" | "json">(null);
  const [shelfId, setShelfId] = useState<(typeof SHELVES)[number]["id"]>("preferences");

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1600);
    return () => window.clearTimeout(timer);
  }, [copied]);

  useEffect(() => {
    if (!deskCopied) return;
    const timer = window.setTimeout(() => setDeskCopied(null), 1600);
    return () => window.clearTimeout(timer);
  }, [deskCopied]);

  useEffect(() => {
    const id = "landing-fonts";
    if (document.getElementById(id)) return;
    const link = document.createElement("link");
    link.id = id;
    link.rel = "stylesheet";
    link.href =
      "https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600&family=Instrument+Sans:wght@400;500;600&family=JetBrains+Mono:wght@400;500&family=Space+Grotesk:wght@600;700&family=Spline+Sans+Mono:wght@400;500&family=Wix+Madefor+Display:wght@600;700&family=Material+Symbols+Outlined:opsz,wght,FILL,GRAD@24,500,0,0&display=swap";
    document.head.append(link);
  }, []);

  async function copyText(value: string, mark: () => void) {
    try {
      await navigator.clipboard.writeText(value);
      mark();
      return;
    } catch {
      // The clipboard API can refuse when the page is unfocused. Fall back.
    }
    const area = document.createElement("textarea");
    area.value = value;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.left = "-9999px";
    document.body.append(area);
    area.select();
    const ok = document.execCommand("copy");
    area.remove();
    if (ok) mark();
  }

  function copyInstall() {
    void copyText(INSTALL_LATEST, () => setCopied(true));
  }

  const deskFiles =
    deskRoute === "shelves"
      ? SHELF_FILES
      : deskRoute === "skills"
        ? BUNDLED_SKILLS.map(([slug]) => ({ id: slug, label: slug }))
        : TERMINAL_FILES;
  const openFile = deskFiles.find((item) => item.id === openFileId) ?? null;
  const shelf = SHELVES.find((item) => item.id === shelfId) ?? SHELVES[0];

  return (
    <div className="landing">
      <header className="landingBar">
        <div className="landingFrame">
          <a className="landingBrand" href="#top">
            <span className="landingMark">
              <img src={`${import.meta.env.BASE_URL}favicon.png`} alt="" />
            </span>
            Paiku
          </a>
          <nav className="landingNav" aria-label="Primary">
            <a href="#install">Install</a>
            <a href="#howitworks">How it works</a>
            <a href="#shelves">Shelves</a>
            <a href="#skills">Skills</a>
          </nav>
          <div className="landingActions">
            <button
              type="button"
              className="themeSwitch"
              role="switch"
              aria-label="Dark mode"
              aria-checked={colorMode === "dark"}
              onClick={onToggleColorMode}
            >
              <span className="themeSwitchThumb" />
            </button>
            <a className="landingGhost" href={RELEASES_URL} target="_blank" rel="noopener noreferrer">
              Releases
              <Icon name="arrow_outward" />
            </a>
            <a className="landingCoffeeNav" href={COFFEE_URL} target="_blank" rel="noopener noreferrer">
              <Icon name="local_cafe" />
              Buy me a coffee
            </a>
          </div>
        </div>
      </header>

      <main id="top">
        <section id="install" className="landingHero">
          <div className="landingWrap landingHeroInner">
            <p className="landingPill">
              <span className="landingPillDot" aria-hidden="true" />
              Native desk, built in Rust
            </p>
            <div className="landingHeadline">
              <h1>
                A light native desk with a built-in terminal for Claude Code,
                Cursor, and the agents you already run.
              </h1>
              <p>
                Open a folder. Terminal and file tree in one window. Notes stay on disk so every
                tool can use the same context.
              </p>
            </div>

            <div className="landingInstallBlock">
              <div className="landingInstall">
                <pre>
                  <span className="landingPrompt" aria-hidden="true">
                    $
                  </span>
                  <code>{INSTALL_LATEST}</code>
                </pre>
                <button
                  type="button"
                  className="landingCopyBtn"
                  aria-label="Copy install command"
                  onClick={() => void copyInstall()}
                >
                  <Icon name={copied ? "check" : "content_copy"} />
                  <span className="landingCopyLabel">{copied ? "Copied" : "Copy"}</span>
                </button>
              </div>
              <p className="landingInstallNote">
                Installs the latest build for this Mac. Other platforms and older versions are on
                the{" "}
                <a href={RELEASES_URL} target="_blank" rel="noopener noreferrer">
                  releases page
                </a>
                .
              </p>
            </div>

            <div className="landingStage">
              <div className="landingTabs" role="tablist" aria-label="App preview mode">
                <button
                  type="button"
                  role="tab"
                  aria-selected={preview === "shot"}
                  onClick={() => setPreview("shot")}
                >
                  <Icon name="screenshot_monitor" />
                  App Screenshot
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={preview === "live"}
                  onClick={() => setPreview("live")}
                >
                  <Icon name="interactive_space" />
                  Interactive Desk
                </button>
              </div>

              <div className="landingWindow">
                {preview === "shot" ? (
                  <div className="landingShotStage">
                    <div className="landingShotFrame">
                      <img
                        src={windowShot}
                        alt="Paiku window with a folder, a Markdown note, and a terminal"
                      />
                    </div>
                    <ul className="landingCallouts">
                      <li>
                        <Icon name="account_tree" />
                        <span className="landingCalloutCopy">
                          <strong>File tree</strong>
                          The folder you opened
                        </span>
                      </li>
                      <li>
                        <Icon name="menu_book" />
                        <span className="landingCalloutCopy">
                          <strong>Markdown preview</strong>
                          Read-only, beside the terminal
                        </span>
                      </li>
                      <li>
                        <Icon name="terminal" />
                        <span className="landingCalloutCopy">
                          <strong>Terminal</strong>
                          Agents run here
                        </span>
                      </li>
                    </ul>
                  </div>
                ) : (
                  <div className="landingDesk">
                    <div className="landingDeskTitle">
                      <span className="landingTraffic" aria-hidden="true">
                        <i />
                        <i />
                        <i />
                      </span>
                      <span className="landingDeskTitleName">Paiku</span>
                      <span />
                    </div>
                    <div className="landingDeskModes">
                      <span className="landingDeskFolder">paiku-app</span>
                      <div className="landingModeTabs" role="tablist" aria-label="Workspace modes">
                        {DESK_ROUTES.map(([route, label]) => (
                          <button
                            key={route}
                            type="button"
                            role="tab"
                            aria-selected={deskRoute === route}
                            onClick={() => {
                              setDeskRoute(route);
                              setOpenFileId(null);
                            }}
                          >
                            {label}
                          </button>
                        ))}
                      </div>
                    </div>
                    {deskRoute === "terminal" ? (
                      <div className="landingSessionStrip">
                        <div role="tablist" aria-label="Terminal sessions">
                          <span role="tab" aria-selected="true">
                            Terminal
                          </span>
                        </div>
                        <button type="button" aria-label="New terminal tab">
                          +
                        </button>
                      </div>
                    ) : null}
                    {deskRoute === "mcp" ? (
                      <div className="landingConnect">
                        <h3>MCP</h3>
                        <p>{MCP_BLURB}</p>
                        <article className="landingConnectCard">
                          <header>
                            <h4>Agent setup prompt</h4>
                            <button
                              type="button"
                              onClick={() =>
                                void copyText(MCP_SETUP_PROMPT, () => setDeskCopied("prompt"))
                              }
                            >
                              {deskCopied === "prompt" ? "Copied" : "Copy setup prompt"}
                            </button>
                          </header>
                          <pre>{MCP_SETUP_PROMPT}</pre>
                        </article>
                        <article className="landingConnectCard">
                          <header>
                            <h4>Cursor MCP config (mcpServers)</h4>
                            <button
                              type="button"
                              onClick={() =>
                                void copyText(MCP_CURSOR_JSON, () => setDeskCopied("json"))
                              }
                            >
                              {deskCopied === "json" ? "Copied" : "Copy Cursor JSON"}
                            </button>
                          </header>
                          <pre>{MCP_CURSOR_JSON}</pre>
                        </article>
                      </div>
                    ) : (
                      <div
                        className={`landingDeskBody${deskRoute === "terminal" ? " isTerminal" : ""}`}
                      >
                        <div className="landingTree" role="listbox" aria-label="Workspace files">
                          {deskFiles.map((item) => (
                            <button
                              key={item.id}
                              type="button"
                              className="landingFile"
                              aria-selected={item.id === openFile?.id}
                              onClick={() => setOpenFileId(item.id)}
                            >
                              {item.label}
                            </button>
                          ))}
                        </div>
                        <div className="landingPreview" aria-label="File preview">
                          {openFile ? (
                            <>
                              <div className="landingPreviewTabs">
                                <span className="landingPreviewTab">
                                  {openFile.label}
                                  <button
                                    type="button"
                                    aria-label={`Close ${openFile.label}`}
                                    onClick={() => setOpenFileId(null)}
                                  >
                                    ×
                                  </button>
                                </span>
                              </div>
                              <div className="landingPreviewBody">
                                {filePreview(deskRoute, openFile.id)}
                              </div>
                            </>
                          ) : (
                            <p className="landingPreviewEmpty">Select a file to preview.</p>
                          )}
                        </div>
                        {deskRoute === "terminal" ? (
                          <div
                            className="landingTermPane"
                            aria-label="Terminal"
                            onMouseDown={(event) => event.preventDefault()}
                          >
                            <span className="landingTermPrompt">paiku-app %</span>
                            <span className="landingTermCaret" aria-hidden="true" />
                          </div>
                        ) : null}
                      </div>
                    )}
                  </div>
                )}
              </div>
            </div>
          </div>
        </section>

        <section id="howitworks" className="landingWrap landingHow">
          <div className="landingSectionHead">
            <h2>How it works</h2>
            <p>
              One native window: folder, preview, and terminal. Agents do the heavy work beside
              your files. Notes stay on disk when something should stick.
            </p>
          </div>
          <ol className="landingFlow">
            {HOW_FLOW.map((step, index) => (
              <li key={step.title}>
                <span className="landingFlowStep" aria-hidden="true">
                  {index + 1}
                </span>
                <strong>{step.title}</strong>
                <p>{step.body}</p>
              </li>
            ))}
          </ol>
        </section>

        <section id="shelves" className="landingBand">
          <div className="landingWrap">
            <div className="landingSectionHead">
              <h2>Shelves</h2>
              <p>
                Agents don’t share memory—you switch tools and start over. Shelves are Markdown
                folders on your machine; every agent that opens them sees the same notes. Git-push
                the folder to share with your team or another computer.
              </p>
              <p>
                Notes land there when something should stick. Agents write Markdown into the right
                shelf—or ask one to follow <code>p-helper</code> and remember this / save that to
                shelves.
              </p>
            </div>
            <div className="landingShelfGrid">
              <div className="landingShelfButtons">
                {SHELVES.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    className="landingShelf"
                    aria-pressed={item.id === shelf.id}
                    onClick={() => setShelfId(item.id)}
                  >
                    <Icon name={item.icon} />
                    <span>{item.id}</span>
                  </button>
                ))}
              </div>
              <div className="landingShelfPreview">
                <div className="landingShelfPreviewHead">
                  <code>~/Paiku/shelves/{shelf.id}/</code>
                  <span>Shared across all agents</span>
                </div>
                <p>{shelf.desc}</p>
                <code className="landingShelfFiles">{shelf.files}</code>
              </div>
            </div>
          </div>
        </section>

        <section id="skills" className="landingWrap landingSkillsSection">
          <div className="landingSectionHead">
            <h2>
              Bundled skills <span className="landingCount">8</span>
            </h2>
            <p>
              Seeded once. Change or delete them. Ask an agent to follow <code>p-ceo</code> (or
              another skill below) and keep going until the check passes.
            </p>
          </div>
          <div className="landingSkillExample">
            <h3>Example</h3>
            <p className="landingSkillPrompt">
              Add annual billing. Teams pay once a year and can invite five people.
            </p>
            <p>
              <code>p-ceo</code> clarifies if needed, splits the work, then{" "}
              <code>p-pm</code> / <code>p-dev</code> / <code>p-qa</code> ship each piece.{" "}
              <code>p-helper</code> remembers decisions for next time.
            </p>
          </div>
          <ul className="landingSkills">
            {BUNDLED_SKILLS.map(([slug, line]) => (
              <li key={slug}>
                <header>
                  <code>{slug}</code>
                </header>
                <p>{line}</p>
              </li>
            ))}
          </ul>
        </section>

        <section id="mcp" className="landingBand">
          <div className="landingWrap landingMcpSimple">
            <h2>Optional search tools</h2>
            <p>
              Agents already read and write notes as files. MCP is optional for keyword search from
              Connect—you can leave it off.
            </p>
          </div>
        </section>
      </main>

      <footer className="landingFoot">
        <div className="landingFrame">
          <p>
            <strong>Paiku</strong>
            <span>· Stays on your machine</span>
          </p>
          <div className="landingActions">
            <a href={RELEASES_URL} target="_blank" rel="noopener noreferrer">
              Releases
            </a>
            <a className="landingGhost" href={COFFEE_URL} target="_blank" rel="noopener noreferrer">
              <Icon name="local_cafe" />
              Buy me a coffee
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}
