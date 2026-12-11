export default function LookupDemo() {
  return (
    <figure className="overflow-hidden rounded-xl border border-line bg-screen text-screen-fg shadow-[0_20px_60px_-30px_rgb(0_0_0/0.6)]">
      <div className="flex items-center justify-between border-b border-white/10 px-4 py-2.5 font-mono text-xs text-white/50">
        <span>agent → rust-anything-pro</span>
        <span>crate_lookup</span>
      </div>
      <div className="space-y-4 px-4 py-4 font-mono text-[13px] leading-relaxed">
        <p>
          <span className="text-white/45">{'{ '}</span>
          <span className="text-white/60">ecosystem:</span> <span className="text-[#e0a77f]">"npm"</span>
          <span className="text-white/45">, </span>
          <span className="text-white/60">package:</span> <span className="text-[#e0a77f]">"axios"</span>
          <span className="text-white/45">{' }'}</span>
        </p>
        <div className="border-l-2 border-[#e0763f] pl-3">
          <p>
            <span className="text-white/50">use</span> <span className="font-semibold text-white">reqwest</span>
            <span className="text-white/50">, HTTP client</span>
          </p>
          <p className="mt-3 text-white/50">differences</p>
          <ul className="mt-1 space-y-1.5">
            <li>axios rejects on non-2xx status by default; reqwest returns Ok and needs error_for_status().</li>
            <li>axios parses JSON bodies automatically.</li>
          </ul>
        </div>
      </div>
      <figcaption className="border-t border-white/10 px-4 py-2.5 text-xs text-white/50">
        A real answer from the index, before your agent writes a line of Rust.
      </figcaption>
    </figure>
  )
}
