import useCopy from '../useCopy'
import { useEffect, useState } from 'react'
import { fill, withLocale } from '../../lib/locales'

export const BUDGET_TEXT = {
  title: 'Can one function hit your goal?',
  intro: 'Use a profile from a typical run or try the example. The calculation stays in your browser.',
  share: 'Time in one function',
  goal: 'Target speedup for the whole run',
  aim: ['Aim for', 'on this function.'],
  tooSmall: 'One function won’t be enough.',
  why: 'In a 100 ms run, this function must drop from {share} ms to about {budget} ms. Benchmark it before porting more code.',
  whyNot:
    'The rest of the program already takes {rest} ms of every 100 ms. That uses the entire {total} ms budget or more. Profile a larger section first.',
  assumes: 'This assumes the remaining work stays fixed and the Rust call adds no overhead.',
  compare: 'Compare free and Pro estimates →',
  measure: 'Measure with the free CLI →',
  copy: 'Copy review note',
  copied: 'Review note copied',
  manual: 'Review note to copy manually',
  brief: {
    title: 'Rust migration review · scenario only',
    scenario: 'One function uses {share}% of runtime. Target for the full run is {goal}×.',
    assumes: 'Assumes fixed remaining work and no additional call overhead.',
    possible:
      'Benchmark the function against a {target}× speedup target. Recheck the full workload and compare outputs before rollout.',
    impossible: 'This function alone cannot meet the goal. Profile a larger section before porting.',
    stop: 'Stop if behavior changes or the whole workload misses its target.',
  },
}

export default function SpeedBudget({ t = BUDGET_TEXT, locale = 'en' }: { t?: typeof BUDGET_TEXT; locale?: string }) {
  const [ready, setReady] = useState(false)
  useEffect(() => setReady(true), [])
  const [share, setShare] = useState(62)
  const [goal, setGoal] = useState(2)
  // Amdahl's law, normalized to a 100-unit run. Zero remaining time
  // would require an infinitely fast function.
  const budget = 100 / goal - (100 - share)
  const possible = budget > 0
  const target = (Math.ceil(share / budget * 100 - 1e-9) / 100).toFixed(2)
  const guide = withLocale('/docs/concepts/worth-it', locale)
  const values = {
    share: String(share),
    goal: String(goal),
    target,
    budget: String(Number(budget.toFixed(2))),
    rest: String(100 - share),
    total: String(Number((100 / goal).toFixed(2))),
  }
  const brief = [
    t.brief.title,
    fill(t.brief.scenario, values),
    t.brief.assumes,
    fill(possible ? t.brief.possible : t.brief.impossible, values),
    t.brief.stop,
    'https://rustanything.ai' + guide,
  ].join('\n')
  const { copy, copied, failed } = useCopy(brief)
  const link = 'font-semibold text-fg underline underline-offset-4 hover:text-rust'
  return (
    <section id="speed-budget" aria-labelledby="budget-title" className="mt-12 grid scroll-mt-24 gap-6 rounded-xl border border-line bg-card p-5 sm:p-8 lg:grid-cols-2 lg:gap-12">
      <div>
        <h2 id="budget-title" className="font-display text-2xl font-semibold tracking-tight sm:text-3xl">{t.title}</h2>
        <p className="mt-2 text-sm leading-relaxed text-muted">{t.intro}</p>
        <label htmlFor="share" className="mt-5 flex justify-between gap-2 font-medium">{t.share} <span className="text-rust">{share}%</span></label>
        <input disabled={!ready} type="range" min="1" max="100" id="share" aria-valuetext={share + '%'} value={share} onChange={e => setShare(Number(e.target.value))} className="h-9 w-full cursor-pointer accent-rust" />
        <fieldset disabled={!ready}>
          <legend className="mb-2 font-medium">{t.goal}</legend>
          <div className="flex gap-2">
            {[1.3, 1.5, 2, 3].map(n => (
              <label key={n} className="flex-1 cursor-pointer">
                <input type="radio" className="peer sr-only" name="speed-goal" checked={goal === n} onChange={() => setGoal(n)} />
                <span className="block rounded-md border border-line py-2 text-center font-semibold peer-checked:border-rust peer-checked:bg-brand-soft peer-checked:text-rust peer-focus-visible:outline">{n}×</span>
              </label>
            ))}
          </div>
        </fieldset>
      </div>
      <div className="flex flex-col justify-center border-t border-line pt-5 lg:border-s lg:border-t-0 lg:ps-10 lg:pt-0">
        <div role="status" aria-atomic="true">
          <p className="font-display text-2xl font-semibold tracking-tight">
            {possible ? <>{t.aim[0]} <span className="text-rust">{target}×</span>{t.aim[1] && ` ${t.aim[1]}`}</> : t.tooSmall}
          </p>
          <p className="mt-3 leading-relaxed">
            {fill(possible ? t.why : t.whyNot, values)}
          </p>
        </div>
        <p className="mt-3 text-sm leading-relaxed text-muted">{t.assumes}</p>
        <a href={possible ? '#sample-answer' : guide} className={link + ' mt-5'}>{possible ? t.compare : t.measure}</a>
        <button disabled={!ready} type="button" onClick={copy} className="mt-3 self-start rounded-md border border-line px-3 py-2 text-sm font-semibold hover:bg-brand-soft" aria-live="polite">
          {copied ? t.copied : t.copy}
        </button>
        {failed && <textarea readOnly aria-label={t.manual} className="mt-2 w-full bg-bg p-2 text-sm" rows={6} value={brief} />}
      </div>
    </section>
  )
}
