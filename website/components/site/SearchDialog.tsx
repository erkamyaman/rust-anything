import type { Messages } from '../../lib/messages/en'
import { useEffect, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { SearchIcon, CloseIcon } from './icons'
import { PRO_SEARCH } from '../../lib/proSearch'
import { withLocale } from '../../lib/locales'

interface Entry {
  href: string
  title: string
  description: string
  headings: { text: string; slug: string }[]
  body: string
}

interface Hit {
  href: string
  title: string
  sub: string
  snippet: string
  score: number
}

const indexPromises = new Map<string, Promise<Entry[]>>()
function loadIndex(locale: string) {
  let p = indexPromises.get(locale)
  if (!p) {
    const pro =
      locale === 'zh' ? import('../../lib/zh/proSearch').then((m) => m.PRO_SEARCH_ZH) : Promise.resolve(PRO_SEARCH)
    p = Promise.all([fetch(`/search-index.${locale}.json`), pro])
      .then(async ([r, t]) => {
        if (!r.ok) throw new Error('Search unavailable')
        const docs = await r.json()
        if (!Array.isArray(docs)) throw new Error('Invalid search index')
        const L = (path: string) => withLocale(path, locale)
        return [
          { ...t.pro, href: L('/pro'), headings: [] },
          { ...t.security, href: L('/pro#security'), headings: [] },
          ...t.skills.map((skill) => ({
            href: L('/pro#' + skill.id),
            title: skill.title,
            description: skill.description,
            headings: [],
            body: skill.id + ' · ' + t.skill + ' · ' + skill.description,
          })),
          { ...t.setup, href: L('/pro/setup'), headings: [] },
          { ...t.verify, href: '/verify', headings: [] },
          ...docs,
        ]
      })
      .catch((error) => {
        indexPromises.delete(locale)
        throw error
      })
    indexPromises.set(locale, p)
  }
  return p
}

function search(entries: Entry[], query: string): Hit[] {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean)
  if (!terms.length) return []
  const hits: Hit[] = []
  for (const e of entries) {
    const title = e.title.toLowerCase()
    const body = e.body.toLowerCase()
    if (
      !terms.every(
        (t) => title.includes(t) || body.includes(t) || e.headings.some((h) => h.text.toLowerCase().includes(t)),
      )
    )
      continue
    let score = 0
    for (const t of terms) {
      if (title.includes(t)) score += title.startsWith(t) ? 12 : 8
      if (e.description.toLowerCase().includes(t)) score += 3
      score += Math.min(5, body.split(t).length - 1) * 0.5
    }
    const heading = e.headings.find((h) => terms.every((t) => h.text.toLowerCase().includes(t)))
    const at = body.indexOf(terms[0])
    const snippet =
      at === -1 ? e.description : (at > 40 ? '…' : '') + e.body.slice(Math.max(0, at - 40), at + 110).trim() + '…'
    hits.push({ href: e.href, title: e.title, sub: '', snippet, score })
    if (heading) {
      hits.push({ href: `${e.href}#${heading.slug}`, title: heading.text, sub: e.title, snippet: '', score: score + 4 })
    }
  }
  return hits.sort((a, b) => b.score - a.score).slice(0, 12)
}

export function SearchButton({
  onOpen,
  compact,
  ui,
  disabled,
}: {
  disabled?: boolean
  onOpen: () => void
  compact?: boolean
  ui: Messages['ui']
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onOpen}
      className={
        compact
          ? 'inline-flex h-9 w-9 items-center justify-center rounded-md text-muted hover:bg-bg-soft hover:text-fg'
          : 'inline-flex h-9 w-44 items-center gap-2 whitespace-nowrap rounded-lg border border-line bg-bg-soft px-3 text-sm text-muted hover:text-fg lg:w-60'
      }
      aria-label={ui.searchDocs}
    >
      <SearchIcon />
      {!compact && (
        <>
          <span className="flex-1 truncate text-start">{ui.searchButton}</span>
          <kbd className="rounded border border-line bg-bg px-1.5 font-sans text-[11px]">⌘ K</kbd>
        </>
      )}
    </button>
  )
}

export default function SearchDialog({
  open,
  onClose,
  ui,
  locale,
}: {
  open: boolean
  onClose: () => void
  ui: Messages['ui']
  locale: string
}) {
  const [entries, setEntries] = useState<Entry[]>([])
  const [query, setQuery] = useState('')
  const [active, setActive] = useState(0)
  const input = useRef<HTMLInputElement>(null)
  const hits = useMemo(() => search(entries, query), [entries, query])

  const dialog = useRef<HTMLDialogElement>(null)
  const [state, setState] = useState<'loading' | 'ready' | 'error'>('loading')
  useEffect(() => {
    if (!open) return
    const modal = dialog.current
    let cancelled = false
    const previousFocus = document.activeElement
    const overflow = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    modal?.showModal()
    input.current?.focus()
    setState('loading')
    setActive(0)
    loadIndex(locale).then(
      (docs) => {
        if (cancelled) return
        setEntries(docs)
        setState('ready')
      },
      () => {
        if (!cancelled) setState('error')
      },
    )
    return () => {
      cancelled = true
      modal?.close()
      document.body.style.overflow = overflow
      if (previousFocus instanceof HTMLElement) previousFocus.focus({ preventScroll: true })
    }
  }, [open, locale])

  useEffect(() => setActive(0), [query])
  useEffect(() => {
    dialog.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })
  }, [active, hits])

  if (!open) return null

  const go = (hit: Hit | undefined) => {
    if (!hit) return
    onClose()
    window.location.href = hit.href
  }

  return createPortal(
    <dialog
      ref={dialog}
      className="fixed inset-0 mx-auto mt-[10dvh] max-h-[85dvh] w-[calc(100%-2rem)] max-w-xl rounded-xl border border-line bg-bg text-fg shadow-2xl backdrop:bg-black/50 backdrop:backdrop-blur-sm"
      aria-label={ui.searchDocs}
      onCancel={onClose}
      onMouseDown={(event) => {
        if (event.target !== event.currentTarget) return
        const box = event.currentTarget.getBoundingClientRect()
        if (
          event.clientX < box.left ||
          event.clientX > box.right ||
          event.clientY < box.top ||
          event.clientY > box.bottom
        )
          onClose()
      }}
    >
      <div className="flex items-center gap-3 border-b border-line px-4 focus-within:border-brand focus-within:shadow-[inset_0_-1px_0_var(--brand)]">
        <SearchIcon className="text-muted" />
        <input
          ref={input}
          role="combobox"
          aria-autocomplete="list"
          aria-controls="search-results"
          aria-expanded={!!hits.length}
          aria-activedescendant={hits[active] ? `search-hit-${active}` : undefined}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing || !hits.length) return
            if (e.key === 'ArrowDown') {
              e.preventDefault()
              setActive((a) => Math.min(a + 1, hits.length - 1))
            } else if (e.key === 'ArrowUp') {
              e.preventDefault()
              setActive((a) => Math.max(a - 1, 0))
            } else if (e.key === 'Enter') {
              e.preventDefault()
              go(hits[active])
            }
          }}
          placeholder={ui.searchPlaceholder}
          className="h-14 min-w-0 flex-1 bg-transparent text-base text-fg placeholder:text-muted focus-visible:outline-offset-[-3px]"
          aria-label={ui.searchQuery}
        />
        <button
          type="button"
          aria-label={ui.closeSearch}
          className="flex h-10 w-10 items-center justify-center rounded-md hover:bg-bg-soft"
          onClick={onClose}
        >
          <CloseIcon />
        </button>
      </div>
      {state === 'error' ? (
        <p role="alert" className="p-4 text-sm">
          {ui.searchError}{' '}
          <a className="underline" href={withLocale('/docs/introduction/what-is-rust-anything', locale)}>
            {ui.docs}
          </a>
        </p>
      ) : (
        !hits.length && (
          <p className="px-3 py-6 text-center text-sm text-muted" role="status">
            {state === 'loading' ? ui.searchLoading : query ? ui.searchNone : ui.searchEmpty}
          </p>
        )
      )}
      <ul
        id="search-results"
        aria-label={ui.searchDocs}
        className="max-h-[60dvh] overflow-y-auto p-2 empty:hidden"
        role="listbox"
      >
        {hits.map((hit, i) => (
          <li key={hit.href + i} role="none">
            <a
              id={`search-hit-${i}`}
              role="option"
              aria-selected={i === active}
              tabIndex={-1}
              href={hit.href}
              onClick={onClose}
              onMouseEnter={() => setActive(i)}
              className={`block rounded-lg px-3 py-2.5 ${i === active ? 'bg-brand-soft' : ''}`}
            >
              <div className="text-sm font-medium text-fg">
                {hit.sub && <span className="text-muted">{hit.sub} › </span>}
                {hit.title}
              </div>
              {hit.snippet && <div className="mt-0.5 line-clamp-2 text-xs text-muted">{hit.snippet}</div>}
            </a>
          </li>
        ))}
      </ul>
    </dialog>,
    document.body,
  )
}
