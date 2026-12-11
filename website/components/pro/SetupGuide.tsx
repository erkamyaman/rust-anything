import { useState } from 'react'
import { CheckIcon, CopyIcon } from '../site/icons'
import { MCP_URL, PORTAL_URL } from '../../lib/pro'

type Client = 'claude' | 'codex' | 'cursor' | 'vscode'

const PLACEHOLDER = 'RA_PRO-YOUR-KEY'

function snippets(key: string): Record<Client, { file?: string; lang: 'shell' | 'json'; code: string; note: string }> {
  const auth = `Bearer ${key}`
  return {
    claude: {
      lang: 'shell',
      code: `claude mcp add --transport http --scope user rust-anything-pro \\\n  ${MCP_URL} \\\n  --header "Authorization: ${auth}"`,
      note: 'Run it once in a terminal. --scope user makes the server available in every project. Restart Claude Code, then run /mcp to see rust-anything-pro connected.',
    },
    codex: {
      lang: 'shell',
      code: `echo 'export RUST_ANYTHING_PRO_KEY="${key}"' >> ~/.zshrc\nsource ~/.zshrc\ncodex mcp add rust-anything-pro --url ${MCP_URL} \\\n  --bearer-token-env-var RUST_ANYTHING_PRO_KEY`,
      note: 'Codex reads the key from an environment variable, so it never sits in config.toml. Using bash? Replace ~/.zshrc with ~/.bashrc. Start Codex from a new terminal.',
    },
    cursor: {
      file: '~/.cursor/mcp.json',
      lang: 'json',
      code: JSON.stringify(
        { mcpServers: { 'rust-anything-pro': { url: MCP_URL, headers: { Authorization: auth } } } },
        null,
        2,
      ),
      note: 'If the file already has an mcpServers block, add only the rust-anything-pro entry to it. Then check Cursor Settings → MCP for a green dot.',
    },
    vscode: {
      file: '.vscode/mcp.json',
      lang: 'json',
      code: JSON.stringify(
        { servers: { 'rust-anything-pro': { type: 'http', url: MCP_URL, headers: { Authorization: auth } } } },
        null,
        2,
      ),
      note: 'Put it in your project, or run "MCP: Open User Configuration" to use it everywhere. Keep .vscode/mcp.json out of git, since it holds your key.',
    },
  }
}

const TABS: { key: Client; label: string }[] = [
  { key: 'claude', label: 'Claude Code' },
  { key: 'codex', label: 'Codex' },
  { key: 'cursor', label: 'Cursor' },
  { key: 'vscode', label: 'VS Code' },
]

const CHECK_PROMPT = 'Use rust-anything-pro to look up the npm package express.'
const KEY_SHAPE = /^RA_PRO-[0-9A-F]{8}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{12}$/i

function Step({ n, title, done, last, children }: { n: number; title: string; done?: boolean; last?: boolean; children: React.ReactNode }) {
  return (
    <li className="relative grid grid-cols-[2rem_1fr] gap-x-4">
      {!last && <span aria-hidden="true" className="absolute top-9 bottom-0 left-4 w-px -translate-x-1/2 bg-line" />}
      <span
        aria-hidden="true"
        className={`flex h-8 w-8 items-center justify-center rounded-full border text-sm font-semibold ${
          done ? 'border-[#63c3a7] bg-[#63c3a7]/15 text-[#63c3a7]' : 'border-rust/60 bg-rust/10 text-rust'
        }`}
      >
        {done ? <CheckIcon /> : n}
      </span>
      <div className={`min-w-0 ${last ? '' : 'pb-10'}`}>
        <h3 className="pt-1 font-semibold">{title}</h3>
        <div className="mt-3">{children}</div>
      </div>
    </li>
  )
}

function CopyButton({ text }: { text: string }) {
  const [copied, setCopied] = useState(false)
  return (
    <button
      type="button"
      onClick={() =>
        navigator.clipboard?.writeText(text).then(
          () => {
            setCopied(true)
            setTimeout(() => setCopied(false), 1800)
          },
          () => {},
        )
      }
      className="inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-xs text-white/55 hover:text-white"
    >
      {copied ? <CheckIcon className="text-[#63c3a7]" /> : <CopyIcon />}
      {copied ? 'Copied' : 'Copy'}
    </button>
  )
}

export default function SetupGuide() {
  const [key, setKey] = useState('')
  const [tab, setTab] = useState<Client>('claude')
  const trimmed = key.trim()
  const valid = KEY_SHAPE.test(trimmed)
  const current = snippets(trimmed || PLACEHOLDER)[tab]

  return (
    <ol className="rounded-xl border border-line bg-card p-5 sm:p-7">
      <Step n={1} title="Paste your key" done={valid}>
        <input
          id="pro-key"
          aria-label="Your Pro key"
          value={key}
          onChange={(e) => setKey(e.target.value)}
          placeholder="RA_PRO-…"
          autoComplete="off"
          spellCheck={false}
          className={`block w-full rounded-[3px] border bg-bg px-3 py-2.5 font-mono text-sm outline-none ${
            valid ? 'border-[#63c3a7]/70' : trimmed ? 'border-rust' : 'border-line focus:border-rust'
          }`}
        />
        <p className="mt-2 text-xs text-muted" aria-live="polite">
          {valid
            ? 'Looks right. The commands below now use it. It stays on this page.'
            : trimmed
              ? 'That doesn\'t look like a full key yet. It starts with RA_PRO- and has five groups after it.'
              : <>You see it right after checkout. Lost it? Find it in the{' '}<a className="underline hover:text-fg" href={PORTAL_URL}>customer portal</a>.</>}
        </p>
      </Step>

      <Step n={2} title="Add the server to your agent">
        <div className="overflow-hidden rounded-lg border border-line bg-screen text-screen-fg">
          <div className="flex flex-wrap items-center gap-1 border-b border-white/10 px-2 py-1.5" role="tablist" aria-label="Your agent">
            {TABS.map((t) => (
              <button
                key={t.key}
                type="button"
                role="tab"
                aria-selected={tab === t.key}
                onClick={() => setTab(t.key)}
                className={`rounded-md px-2.5 py-1 text-xs ${tab === t.key ? 'bg-white/10 text-white' : 'text-white/55 hover:text-white'}`}
              >
                {t.label}
              </button>
            ))}
            <span className="ms-auto">
              <CopyButton text={current.code} />
            </span>
          </div>
          {current.file && <p className="px-4 pt-3 font-mono text-xs text-white/50">{current.file}</p>}
          <pre className="overflow-x-auto px-4 py-3 font-mono text-[13px] leading-relaxed whitespace-pre">
            {current.lang === 'shell'
              ? current.code.split('\n').map((l, i, all) => (
                  <div key={l}>
                    {i === 0 || !all[i - 1].endsWith('\\') ? <span className="select-none text-white/35">$ </span> : null}
                    {l}
                  </div>
                ))
              : current.code}
          </pre>
        </div>
        <p className="mt-3 text-sm text-muted">{current.note}</p>
        <details className="mt-2 text-sm text-muted">
          <summary className="cursor-pointer hover:text-fg">Another MCP client?</summary>
          <p className="mt-2">
            Add a streamable HTTP server at <code className="font-mono text-fg">{MCP_URL}</code> and send the header{' '}
            <code className="font-mono text-fg">Authorization: Bearer {'<your key>'}</code>.
          </p>
        </details>
      </Step>

      <Step n={3} title="Check it works" last>
        <div className="flex items-center gap-2 rounded-lg border border-line bg-bg py-1.5 ps-3 pe-1.5">
          <p className="min-w-0 flex-1 font-mono text-sm">{CHECK_PROMPT}</p>
          <span className="shrink-0 rounded-md bg-screen">
            <CopyButton text={CHECK_PROMPT} />
          </span>
        </div>
        <p className="mt-2 text-sm text-muted">
          Ask your agent this. It should name axum and tower-http and list what behaves differently. After that, port as
          usual with the free Rust Anything CLI.
        </p>
      </Step>
    </ol>
  )
}
