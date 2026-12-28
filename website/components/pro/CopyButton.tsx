import useCopy from '../useCopy'
import { AgentCopyIcon, CopyIcon } from '../site/icons'

export const COPY_TEXT = { copied: 'Copied', manual: 'Select and copy manually' }

export default function CopyButton({
  text,
  label,
  prompt = false,
  t = COPY_TEXT,
}: {
  text: string
  label: string
  prompt?: boolean
  t?: typeof COPY_TEXT
}) {
  const { ready, copy, copied, failed } = useCopy(text)

  return (
    <button
      type="button"
      disabled={!ready}
      onClick={copy}
      className="inline-flex min-h-9 items-center gap-1.5 rounded px-2 text-sm font-medium underline-offset-4 hover:underline disabled:cursor-wait [@media(scripting:none)]:hidden"
    >
      {prompt ? <AgentCopyIcon copied={copied} /> : <CopyIcon />}
      <span aria-live="polite">{failed ? t.manual : copied ? t.copied : label}</span>
    </button>
  )
}
