import { MCP_URL, PORTAL_URL } from '../../lib/pro'
import { securityPrompt } from '../../lib/proSecurity'
import { fill, withLocale } from '../../lib/locales'
import Rich from '../Rich'
import CopyButton, { COPY_TEXT } from './CopyButton'

const NAME = 'rust-anything-pro'
const CHECK = `Use ${NAME} to call crate_lookup for the npm package express. Show the tool result.`
const SECURITY = securityPrompt('access-policy')
const SKILLS = `Use ${NAME} to call skills_list. Show the available skills, then fetch the migration-review manifest with skill_get. Do not write files or run commands yet.`
const ENV = 'RUST_ANYTHING_PRO_KEY'

const clients = [
  {
    label: 'Claude Code',
    code: `claude mcp add --transport http --scope user ${NAME} \\\n  ${MCP_URL} \\\n  --header 'Authorization: Bearer \${RUST_ANYTHING_PRO_KEY}'`,
  },
  {
    label: 'Codex',
    code: `codex mcp add ${NAME} --url ${MCP_URL} --bearer-token-env-var ${ENV}`,
  },
  {
    label: 'Cursor',
    code: JSON.stringify(
      {
        mcpServers: { [NAME]: { url: MCP_URL, headers: { Authorization: 'Bearer ${env:RUST_ANYTHING_PRO_KEY}' } } },
      },
      null,
      2,
    ),
  },
  {
    label: 'VS Code',
    code: JSON.stringify(
      {
        mcpServers: {
          [NAME]: {
            type: 'http',
            url: MCP_URL,
            headers: { Authorization: 'Bearer ${RUST_ANYTHING_PRO_KEY}' },
            tools: ['*'],
          },
        },
      },
      null,
      2,
    ),
  },
]

export const SETUP_TEXT = {
  key: {
    title: '1. Get your key from Polar',
    text: 'Use the key shown after checkout or open the [customer portal]({portal}). Keep it out of chat, screenshots and support messages. The examples below contain only references to your key.',
  },
  client: {
    title: '2. Configure your client locally',
    text: 'Choose your client. Keep the variable references in the examples as written.',
    shell: 'How to set the key in Bash or Zsh',
    shellText:
      'Run this in a private terminal. Paste the key at the hidden prompt and press Enter. Launch the client from the same shell. Repeat in each new shell session.',
    note: 'Set {env} to your key in the environment that starts the client. Restart the client from that environment. Keep the key out of shell history and project files.',
    copy: 'Copy {client} setup',
    clients: [
      {
        where: 'Run in your terminal (Bash or Zsh)',
        note: 'Keep the single quotes so the command saves the variable reference. Check /mcp in Claude Code.',
      },
      { where: 'Run in your terminal', note: 'Run codex mcp list to check that the server is enabled.' },
      {
        where: 'Merge into ~/.cursor/mcp.json',
        note: 'Keep other mcpServers entries. Check the server in Cursor’s MCP settings.',
      },
      {
        where: 'Merge into ~/.copilot/mcp-config.json on the host running Copilot',
        note: 'For VS Code with GitHub Copilot, set the variable on the host running Copilot. If COPILOT_HOME is set, use its mcp-config.json instead. Keep other mcpServers entries and start a new Copilot session.',
      },
    ],
  },
  check: {
    title: '3. Check a real lookup',
    text: 'Ask your agent to run this prompt.',
    copy: 'Copy prompt',
    after:
      'Look for a successful `crate_lookup` call on `{name}` in the tool history. An answer from the model alone doesn’t confirm the connection.',
  },
  security: {
    title: 'Run a Security check locally',
    text: 'Start with the [invoice example](/pro#security). Security uses its own tools and requires Python 3.11 or newer.',
    copy: 'Copy Security prompt',
    after: [
      'Download each listed path with `security_get`, starting at offset 0. Follow `next_offset` until null. Verify each byte count and SHA-256 against the manifest, then save the files together in a new private folder.',
      'Review `GUIDE.md` and the script first. Run the synthetic examples from that folder. The broken port should flag one unauthorized write. The fixed port should match all eight cases. Keep your own logs, credentials and captures out of chat.',
    ],
  },
  skills: {
    title: 'Install a migration skill',
    text: 'Choose a task from the [skill catalog](/pro#skills). Start with this prompt to inspect the files for a migration review.',
    copy: 'Copy skill prompt',
    after: [
      'Already using [Actionbook Rust Skills](https://github.com/actionbook/rust-skills)? Ask the Pro server to call `skills_list` with `{"rust_skill":"m01-ownership"}` to find checks for an ownership fix. Try [verify-ownership](/pro#verify-ownership) to see whether two handles still share writes. The filter only needs the skill name.',
      'Ask your agent to download the listed files using `skill_get`, follow each `next_offset` until it is null and verify the file sizes and SHA-256 hashes against the manifest. Save the files together in your private skills directory. Review the instructions before running any scripts.',
      'Migration review uses Rust Anything v6 and Python 3.11 or newer. Run it locally and keep raw recordings out of chat. You can try the [checkout example](/docs/introduction/quick-start#reproduce-the-checkout-example) with synthetic data first.',
    ],
  },
  rustify: {
    title: 'Use Pro in Rustify',
    text: [
      'In [Rustify](/docs/guides/rustify), open **Assess** (⌘5), paste your key into the **Pro key** field and click **Save key**. Measure a workload, then click **Score with Pro** for the verdict, the realistic speedup range and the token cost of each plan.',
      'Rustify keeps the key in your settings folder (`~/Library/Application Support/rustify/pro-key` on a Mac), readable only by you. **Forget key** deletes it. Measuring and porting stay local and free. The key is only sent when you click **Score with Pro**, together with refs (u1, d1...), numbers and public package names. **Show what is sent** prints that request first.',
      'If you added the Pro server to Claude Code or Codex for your user with step 2, the coding tool Rustify starts for a port can use it too.',
    ],
  },
  button: COPY_TEXT,
}

const heading = 'text-xl font-semibold text-fg'
const prose = '[&_a]:underline [&_a]:underline-offset-4 [&_a:hover]:text-fg'

export default function SetupGuide({ t = SETUP_TEXT, locale = 'en' }: { t?: typeof SETUP_TEXT; locale?: string }) {
  const rich = (text: string) => <Rich text={text} locale={locale} />
  const note = fill(t.client.note, { env: ENV })
  return (
    <div className="space-y-9 text-muted [overflow-wrap:anywhere]">
      <section>
        <h2 className={heading}>{t.key.title}</h2>
        <p className="mt-2 [&_a]:text-fg [&_a]:underline [&_a]:underline-offset-4">
          {rich(fill(t.key.text, { portal: PORTAL_URL }))}
        </p>
      </section>
      <section>
        <h2 className={heading}>{t.client.title}</h2>
        <p className="mt-2">{t.client.text}</p>
        <details className="my-4 text-sm">
          <summary className="cursor-pointer py-2 font-medium text-fg underline underline-offset-4">
            {t.client.shell}
          </summary>
          <p>{t.client.shellText}</p>
          <pre className="mt-3 rounded-md bg-screen p-4 text-screen-fg whitespace-pre-wrap">
            <code>{`printf 'Pro key: ' && IFS= read -rs RUST_ANYTHING_PRO_KEY && export RUST_ANYTHING_PRO_KEY && printf '\\n'`}</code>
          </pre>
        </details>
        <div className="mt-4 divide-y divide-line border-y border-line">
          {clients.map(({ label, code }, i) => (
            <details key={label} name="client" className="group">
              <summary className="flex cursor-pointer items-center justify-between py-4 font-medium text-fg hover:text-rust">
                {label}
                <span aria-hidden="true" className="group-open:rotate-45">
                  +
                </span>
              </summary>
              <p className="mb-3 text-sm leading-relaxed">
                {note} {t.client.clients[i].note}
              </p>
              <div className="mb-5 rounded-lg border border-line bg-screen text-screen-fg">
                <div className="flex flex-wrap items-center justify-between gap-x-3 border-b border-white/15 px-4 py-2 text-sm">
                  {t.client.clients[i].where}
                  <CopyButton text={code} label={fill(t.client.copy, { client: label })} t={t.button} />
                </div>
                <pre className="p-4 font-mono text-sm leading-relaxed whitespace-pre-wrap">
                  <code>{code}</code>
                </pre>
              </div>
            </details>
          ))}
        </div>
      </section>
      <section>
        <h2 className={heading}>{t.check.title}</h2>
        <p className="mt-2">{t.check.text}</p>
        <div className="my-3 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-line bg-card p-4 text-fg">
          <p className="min-w-[min(100%,16rem)] flex-1 font-mono text-sm leading-relaxed">{CHECK}</p>
          <CopyButton prompt text={CHECK} label={t.check.copy} t={t.button} />
        </div>
        <p>{rich(fill(t.check.after, { name: NAME }))}</p>
      </section>
      <section id="security-checks" className={`scroll-mt-24 ${prose}`}>
        <h2 className={heading}>{t.security.title}</h2>
        <p className="mt-2">{rich(t.security.text)}</p>
        <div className="my-3 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-line bg-card p-4 text-fg">
          <p className="min-w-0 flex-1 basis-80 font-mono text-sm leading-relaxed [overflow-wrap:anywhere]">{SECURITY}</p>
          <CopyButton prompt text={SECURITY} label={t.security.copy} t={t.button} />
        </div>
        {t.security.after.map((text) => (
          <p key={text} className="mb-3 last:mb-0">
            {rich(text)}
          </p>
        ))}
      </section>
      <section id="install-skills" className={`scroll-mt-24 ${prose}`}>
        <h2 className={heading}>{t.skills.title}</h2>
        <p className="mt-2">{rich(t.skills.text)}</p>
        <div className="my-3 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-line bg-card p-4 text-fg">
          <p className="min-w-[min(100%,16rem)] flex-1 font-mono text-sm leading-relaxed">{SKILLS}</p>
          <CopyButton prompt text={SKILLS} label={t.skills.copy} t={t.button} />
        </div>
        {t.skills.after.map((text) => (
          <p key={text} className="mb-3 last:mb-0">
            {rich(text)}
          </p>
        ))}
      </section>
      <section id="rustify" className={`scroll-mt-24 ${prose}`}>
        <h2 className={heading}>{t.rustify.title}</h2>
        {t.rustify.text.map((text) => (
          <p key={text} className="mt-2 not-first-of-type:mt-3">
            {rich(text)}
          </p>
        ))}
      </section>
    </div>
  )
}
