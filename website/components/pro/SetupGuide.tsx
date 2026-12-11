import { useState } from 'react'
import { CheckIcon, CopyIcon } from '../site/icons'
import { MCP_URL } from '../../lib/pro'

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
  const current = snippets(trimmed || PLACEHOLDER)[tab]

  return (
    <div>
      <label htmlFor="pro-key" className="text-sm font-medium">
        Your key
      </label>
      <input
        id="pro-key"
        value={key}
        onChange={(e) => setKey(e.target.value)}
        placeholder="RA_PRO-…"
        autoComplete="off"
        spellCheck={false}
        className="mt-2 block w-full rounded-[3px] border border-line bg-card px-3 py-2.5 font-mono text-sm outline-none focus:border-rust"
      />
      <p className="mt-2 text-xs text-muted">
        Paste it to fill in the commands below. It stays in this page; nothing is sent anywhere.
      </p>

      <div className="mt-6 overflow-hidden rounded-xl border border-line bg-screen text-screen-fg">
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
      <p className="mt-2 text-sm text-muted">
        Another MCP client? Add a streamable HTTP server at <code className="font-mono text-fg">{MCP_URL}</code> and send
        the header <code className="font-mono text-fg">Authorization: Bearer {'<your key>'}</code>.
      </p>
    </div>
  )
}
