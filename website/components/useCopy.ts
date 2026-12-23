import { useEffect, useState } from 'react'

export default function useCopy(text: string) {
  // False in the server's HTML: a click there does nothing until the page's script runs.
  const [ready, setReady] = useState(false)
  const [result, setResult] = useState<{ text: string; copied: boolean } | null>(null)

  useEffect(() => setReady(true), [])

  useEffect(() => {
    if (!result) return
    const timer = setTimeout(() => setResult(null), result.copied ? 2000 : 5000)
    return () => clearTimeout(timer)
  }, [result])

  async function copy() {
    try {
      await navigator.clipboard.writeText(text)
      setResult({ text, copied: true })
    } catch {
      setResult({ text, copied: false })
    }
  }

  return { ready, copy, copied: result?.text === text && result.copied, failed: result?.text === text && !result.copied }
}
