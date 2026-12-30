// A small engraving. Mirroring the page fan keeps both halves on the same spine.
export function Book() {
  return (
    <svg viewBox="0 0 300 146" aria-hidden="true" className="book">
      <defs>
        <linearGradient id="paper" x2="0.8" y2="1">
          <stop stopColor="#fff8ec" />
          <stop offset="1" stopColor="#ffdbc0" />
        </linearGradient>
        <linearGradient id="edge">
          <stop stopColor="#fd9954" />
          <stop offset="1" stopColor="#e44b1e" />
        </linearGradient>
        <g id="pages" strokeLinejoin="round" strokeLinecap="round">
          <path fill="url(#edge)" d="M151 132Q144 138 135 131C111 116 71 116 44 117L70 61Q135 64 151 110Z" />
          <path fill="#fff5e8" stroke="#ef7135" d="M150 130Q120 108 52 113L75 55Q129 63 150 102Z" />
          {Array.from({ length: 14 }, (_, i) =>
            <path key={i} d={`M150 128 Q${123 - i * .8} ${104 - i * 2.8} ${55 + i * 2.1} ${110 - i * 2.15} L${78 + i * 1.65} ${52 - i * 1.45} Q132 48 150 95Z`}
              fill="url(#paper)" stroke="#ef793f" strokeWidth=".95" />)}
          <path d="M150 128Q132 86 87 76L104 29Q145 43 150 80Z" fill="url(#paper)" stroke="#f37938" strokeWidth="1.5"/>
          {Array.from({length: 7}, (_, i) =>
            <path key={i} d={`M${109 - 1.6*i} ${39 + i*5} Q${133 - i} ${50 + i*4} 144 ${74 + i*4.8}`} stroke="#ff9d62" fill="none" />)}
        </g>
        <path id="glint" d="M0 -12Q1 -1 9 0Q1 1 0 12Q-1 1 -9 0Q-1 -1 0 -12" />
      </defs>
      <ellipse cx="150" cy="134" rx="113" ry="3" fill="#ec6e28" opacity=".11" />
      <use href="#pages" />
      <use href="#pages" transform="translate(300 0) scale(-1 1)" />
      <g fill="#f57b34">
        <use href="#glint" transform="translate(162 22) scale(1.13)" />
        <use href="#glint" transform="translate(67 35) scale(.8)" />
        <use href="#glint" transform="translate(256 64) scale(.68)" />
        <use href="#glint" transform="translate(35 85) scale(.5)" />
        <circle cx="224" cy="24" r="2" /><circle cx="135" cy="22" r="1.6" />
        <circle cx="266" cy="94" r="1.8" /><circle cx="45" cy="57" r="1.7" />
      </g>
      <path d="M145 42l-4 -9m19 12 4 -5m-82 4 -5 -5m144 7 6 -7" fill="none" stroke="#ff924a" strokeWidth="2" strokeLinecap="round" />
    </svg>
  )
}
