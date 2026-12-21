// Writes the GitHub release notes for Looma One from the Conventional Commits since the previous
// stable release: grouped sections, credited contributors, download table and a changelog link.
//
//   node scripts/release-notes.mjs > release-notes.md
//
// Environment (set by .github/workflows/release.yml): REPO (owner/name), TAG, STABLE ("true"/"false"),
// HEAD_SHA, GH_TOKEN. Run it from a full clone (fetch-depth: 0) so previous tags are available.
// An optional hand-written introduction can live in .github/release-notes/<tag>.md.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { pathToFileURL } from 'node:url';

/** Sections in display order. Everything else is folded into a collapsed "Maintenance" block. */
export const SECTIONS = [
  { id: 'breaking', title: '⚠️ Breaking changes' },
  { id: 'feat', title: '✨ New features' },
  { id: 'fix', title: '🐛 Bug fixes' },
  { id: 'security', title: '🔒 Security' },
  { id: 'perf', title: '⚡ Performance' },
  { id: 'docs', title: '📚 Documentation' },
];

/** People who are not credited: bots and AI assistants. */
const IGNORED_PERSON = /\[bot\]|github-actions|dependabot|renovate|noreply@anthropic\.com/i;
/** Commits that carry no information for readers. */
const SKIPPED_SUBJECT = /^(Merge (branch|pull request|remote-tracking)|chore\(release\)|Revert "Merge)/i;

const CONVENTIONAL = /^(\w+)(?:\(([^)]+)\))?(!)?:\s+(.+)$/;
const SHORT_SHA = 7;

export function capitalize(text) {
  return text ? text.charAt(0).toUpperCase() + text.slice(1) : text;
}

/** Parses a commit message into its Conventional Commit parts. Never throws. */
export function parseCommit(message) {
  const lines = String(message ?? '').split(/\r?\n/);
  let subject = (lines[0] ?? '').trim();
  const body = lines.slice(1).join('\n');
  let pr = null;
  const prMatch = subject.match(/\s*\(#(\d+)\)\s*$/);
  if (prMatch) {
    pr = Number(prMatch[1]);
    subject = subject.slice(0, prMatch.index).trim();
  }
  const m = subject.match(CONVENTIONAL);
  const breakingFooter = /^BREAKING[ -]CHANGE:\s*(.+)/m.exec(body);
  const parsed = m
    ? { type: m[1].toLowerCase(), scope: m[2] ?? null, breaking: Boolean(m[3]), text: m[4].trim() }
    : { type: 'other', scope: null, breaking: false, text: subject };
  return {
    ...parsed,
    breaking: parsed.breaking || Boolean(breakingFooter),
    breakingNote: breakingFooter ? breakingFooter[1].trim() : null,
    pr,
    skipped: !subject || SKIPPED_SUBJECT.test(subject),
    coAuthors: [...body.matchAll(/^Co-authored-by:\s*(.+?)\s*<([^>]+)>/gim)].map((x) => ({ name: x[1], email: x[2] })),
  };
}

/** Which section a parsed commit belongs to ("maintenance" for build/ci/chore/test/refactor/other). */
export function categorize(commit) {
  if (commit.breaking) return 'breaking';
  if (commit.scope === 'security' || commit.type === 'security') return 'security';
  if (['feat', 'fix', 'perf', 'docs'].includes(commit.type)) return commit.type;
  return 'maintenance';
}

/** GitHub no-reply addresses embed the login: `12345+login@users.noreply.github.com`. */
export function loginFromEmail(email) {
  const m = /^(?:\d+\+)?([A-Za-z0-9-]+)@users\.noreply\.github\.com$/i.exec(email ?? '');
  return m ? m[1] : null;
}

/** Collects the people to credit, merging by login (or e-mail), without bots or AI assistants. */
export function collectContributors(commits) {
  const people = new Map();
  const add = (person) => {
    const label = `${person.name ?? ''} ${person.email ?? ''} ${person.login ?? ''}`;
    if (IGNORED_PERSON.test(label)) return;
    const login = person.login ?? loginFromEmail(person.email);
    const key = (login ?? person.email ?? person.name ?? '').toLowerCase();
    if (!key) return;
    const known = people.get(key);
    if (known) {
      known.commits += 1;
      known.emails.add(person.email);
      return;
    }
    people.set(key, { login, name: person.name || login, commits: 1, emails: new Set([person.email]) });
  };
  for (const c of commits) {
    if (c.author) add(c.author);
    for (const co of c.parsed.coAuthors) add(co);
  }
  return [...people.values()].sort((a, b) => b.commits - a.commits || String(a.name).localeCompare(String(b.name)));
}

function personLink(person) {
  return person.login ? `[@${person.login}](https://github.com/${person.login})` : person.name;
}

function renderItem(commit, repoUrl, showAuthor) {
  const { parsed } = commit;
  const text = parsed.breakingNote && parsed.breaking && parsed.type !== 'other' ? parsed.breakingNote : parsed.text;
  const scope = parsed.scope ? `**${parsed.scope}:** ` : '';
  const sha = commit.sha.slice(0, SHORT_SHA);
  const refs = [`[\`${sha}\`](${repoUrl}/commit/${commit.sha})`];
  if (parsed.pr) refs.push(`[#${parsed.pr}](${repoUrl}/pull/${parsed.pr})`);
  const by = showAuthor && commit.author && !IGNORED_PERSON.test(`${commit.author.name} ${commit.author.email}`)
    ? ` — ${personLink({ login: commit.author.login ?? loginFromEmail(commit.author.email), name: commit.author.name })}`
    : '';
  return `- ${scope}${capitalize(text)} (${refs.join(', ')})${by}`;
}

export function downloadsSection() {
  return [
    '## 📦 Downloads',
    '',
    '| System | File |',
    '| --- | --- |',
    '| **Windows** 10/11 (64-bit) | `*-setup.exe` (recommended) or `*.msi` |',
    '| **macOS** 13.3+ (Apple Silicon and Intel) | `*_universal.dmg` |',
    '| **Linux** | `*.AppImage` (any distro), `*.deb` (Debian/Ubuntu) or `*.rpm` (Fedora/openSUSE) |',
    '| **Portable** (no install) | `Looma-One-portable-*` (Windows `.zip`, Linux AppImage, macOS `.zip`) |',
    '',
    '<details>',
    '<summary>Installing an unsigned build</summary>',
    '',
    '- **Windows:** SmartScreen may show a warning. Choose *More info → Run anyway*.',
    '- **macOS:** if it says the app is damaged or from an unidentified developer, right-click → *Open*, or run',
    '  `xattr -cr "/Applications/Looma One.app"`.',
    '- **Linux (AppImage):** `chmod +x Looma*.AppImage && ./Looma*.AppImage`.',
    '',
    '</details>',
  ].join('\n');
}

function contributorsSection(contributors, newcomers) {
  const humans = contributors.filter((p) => p.login || p.name);
  if (humans.length === 0) return '';
  const lines = ['## 🙌 Contributors', ''];
  const avatars = humans
    .filter((p) => p.login)
    .map(
      (p) =>
        `<a href="https://github.com/${p.login}"><img src="https://github.com/${p.login}.png?size=64" width="32" height="32" alt="@${p.login}" title="@${p.login}" /></a>`,
    );
  if (avatars.length) lines.push(avatars.join(' '), '');
  lines.push(`Thank you to ${humans.map(personLink).join(', ')} for making this release possible.`);
  if (newcomers.length) {
    lines.push('', `🎉 **New contributors:** ${newcomers.map(personLink).join(', ')} — welcome, and thanks for your first contribution!`);
  }
  return lines.join('\n');
}

/**
 * Builds the release notes. `commits` is [{ sha, message, author: { login?, name, email } }].
 * `newcomers` are the contributors with no commit before `prevTag`.
 */
export function renderNotes({ repo, tag, prevTag, stable, commits, intro, contributors, newcomers = [] }) {
  const repoUrl = `https://github.com/${repo}`;
  const entries = commits.map((c) => ({ ...c, parsed: parseCommit(c.message) })).filter((c) => !c.parsed.skipped);
  const buckets = new Map();
  for (const entry of entries) {
    const key = categorize(entry.parsed);
    if (!buckets.has(key)) buckets.set(key, []);
    buckets.get(key).push(entry);
  }
  const showAuthor = contributors.length > 1;
  const out = [];

  if (!stable) {
    out.push(
      `> 🧪 **Pre-release build.** Automatic build of \`${(commits.at(-1)?.sha ?? '').slice(0, SHORT_SHA) || 'main'}\` for testing, not a stable release.` +
        (prevTag ? ` The changes below are everything since **${prevTag}**.` : ''),
      '',
    );
  }
  if (intro?.trim()) out.push(intro.trim(), '');

  for (const section of SECTIONS) {
    const items = buckets.get(section.id);
    if (!items?.length) continue;
    out.push(`## ${section.title}`, '', ...items.map((e) => renderItem(e, repoUrl, showAuthor)), '');
  }
  const maintenance = buckets.get('maintenance');
  if (maintenance?.length) {
    out.push(
      '<details>',
      `<summary>🧰 Maintenance and internals (${maintenance.length})</summary>`,
      '',
      ...maintenance.map((e) => renderItem(e, repoUrl, showAuthor)),
      '',
      '</details>',
      '',
    );
  }
  if (entries.length === 0 && !intro?.trim()) {
    const empty = stable
      ? '_No user-facing changes were recorded for this release._'
      : prevTag
        ? '_No changes since the last stable release._'
        : '_There is no stable release yet: this is an early test build._';
    out.push(empty, '');
  }

  out.push(downloadsSection(), '');
  const people = contributorsSection(contributors, newcomers);
  if (people) out.push(people, '');
  if (prevTag) {
    out.push(`**Full changelog:** [${prevTag}…${stable ? tag : 'HEAD'}](${repoUrl}/compare/${prevTag}...${stable ? tag : (commits.at(-1)?.sha ?? 'main')})`);
  } else {
    out.push(`**Full history:** [commits](${repoUrl}/commits/${tag})`);
  }
  return `${out.join('\n').replace(/\n{3,}/g, '\n\n').trim()}\n`;
}

// ---------------------------------------------------------------------------------------------
// Command-line entry point (not exercised by the unit tests).
// ---------------------------------------------------------------------------------------------

function gh(args) {
  return execFileSync('gh', args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
}

function git(args) {
  return execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 }).trim();
}

/** Latest stable tag that is not the one being released. */
function previousStableTag(currentTag) {
  const tags = git(['tag', '--list', 'v[0-9]*', '--sort=-v:refname']).split('\n').filter(Boolean);
  return tags.find((t) => t !== currentTag && !t.includes('-')) ?? null;
}

function fetchCommits(repo, base, head) {
  const commits = [];
  for (let page = 1; page < 20; page += 1) {
    const data = JSON.parse(gh(['api', `repos/${repo}/compare/${base}...${head}?per_page=100&page=${page}`]));
    for (const c of data.commits ?? []) {
      commits.push({
        sha: c.sha,
        message: c.commit.message,
        author: { login: c.author?.login ?? null, name: c.commit.author?.name, email: c.commit.author?.email },
      });
    }
    if ((data.commits ?? []).length < 100) break;
  }
  return commits; // oldest first, as returned by the API
}

function main() {
  const { REPO: repo, TAG: tag, STABLE, HEAD_SHA: head } = process.env;
  if (!repo || !tag || !head) throw new Error('REPO, TAG and HEAD_SHA are required.');
  const stable = STABLE === 'true';
  // Pre-release builds are named build-N: compare against the last stable tag.
  const prevTag = previousStableTag(stable ? tag : null);
  const introPath = `.github/release-notes/${tag}.md`;
  const intro = fs.existsSync(introPath) ? fs.readFileSync(introPath, 'utf8') : '';

  let commits = [];
  let contributors;
  let newcomers = [];
  if (prevTag) {
    commits = fetchCommits(repo, prevTag, head);
    contributors = collectContributors(commits.map((c) => ({ ...c, parsed: parseCommit(c.message) })));
    const before = new Set(git(['log', prevTag, '--format=%ae']).split('\n').map((e) => e.toLowerCase()));
    newcomers = contributors.filter((p) => ![...p.emails].some((e) => before.has(String(e).toLowerCase())));
  } else {
    // First release: the history is mostly project setup, so list the people instead of every commit.
    const list = JSON.parse(gh(['api', `repos/${repo}/contributors?per_page=100`]));
    contributors = list
      .filter((u) => u.type === 'User' && !IGNORED_PERSON.test(u.login))
      .map((u) => ({ login: u.login, name: u.login, commits: u.contributions, emails: new Set() }));
  }
  process.stdout.write(renderNotes({ repo, tag, prevTag, stable, commits, intro, contributors, newcomers }));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
