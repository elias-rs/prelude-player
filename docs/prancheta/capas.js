// Bespoke high-craft SVG album artworks (100% offline, crisp at any DPR)

export function desenhaCapa(kind = 'solstice', className = '') {
  const map = {
    solstice: `
      <svg class="art-svg ${className}" viewBox="0 0 400 400" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <linearGradient id="sol-bg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#1E1422"/>
            <stop offset="48%" stop-color="#4A2131"/>
            <stop offset="100%" stop-color="#D45A47"/>
          </linearGradient>
          <radialGradient id="sol-sun" cx="50%" cy="46%" r="38%">
            <stop offset="0%" stop-color="#FFE4A3"/>
            <stop offset="52%" stop-color="#FF8C5A"/>
            <stop offset="100%" stop-color="#FF5F52" stop-opacity="0"/>
          </radialGradient>
          <linearGradient id="sol-arch" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stop-color="#120B16"/>
            <stop offset="100%" stop-color="#221321"/>
          </linearGradient>
        </defs>
        <rect width="400" height="400" fill="url(#sol-bg)"/>
        <circle cx="200" cy="182" r="145" fill="url(#sol-sun)"/>
        <circle cx="200" cy="176" r="74" fill="#FFD18A"/>
        <path d="M0 265 Q200 218 400 265 L400 400 L0 400 Z" fill="url(#sol-arch)" opacity="0.96"/>
        <path d="M62 400 L62 292 A138 138 0 0 1 338 292 L338 400" fill="none" stroke="rgba(255,215,160,0.28)" stroke-width="2"/>
        <g opacity="0.16" stroke="#FFE4B5" stroke-width="1">
          <line x1="0" y1="296" x2="400" y2="296"/>
          <line x1="0" y1="318" x2="400" y2="318"/>
          <line x1="0" y1="344" x2="400" y2="344"/>
          <line x1="0" y1="374" x2="400" y2="374"/>
        </g>
        <rect x="24" y="24" width="352" height="352" rx="12" fill="none" stroke="rgba(255,255,255,0.12)" stroke-width="1"/>
        <text x="36" y="54" fill="rgba(255,235,210,0.78)" font-family="Inter, sans-serif" font-size="11" letter-spacing="4" font-weight="600">ANALOG HORIZONS</text>
        <text x="36" y="362" fill="rgba(255,235,210,0.68)" font-family="JetBrains Mono, monospace" font-size="10" letter-spacing="2">01</text>
        <text x="364" y="362" text-anchor="end" fill="rgba(255,235,210,0.68)" font-family="JetBrains Mono, monospace" font-size="10" letter-spacing="2">STEREO</text>
      </svg>`,
    glass: `
      <svg class="art-svg ${className}" viewBox="0 0 400 400" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <linearGradient id="gl-bg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#071222"/>
            <stop offset="55%" stop-color="#0C2A4A"/>
            <stop offset="100%" stop-color="#1E5F8A"/>
          </linearGradient>
          <linearGradient id="gl-prism" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#7EE8FA" stop-opacity="0.92"/>
            <stop offset="100%" stop-color="#4361EE" stop-opacity="0.35"/>
          </linearGradient>
          <radialGradient id="gl-glow" cx="62%" cy="38%" r="48%">
            <stop offset="0%" stop-color="#4CC9F0" stop-opacity="0.65"/>
            <stop offset="100%" stop-color="#4CC9F0" stop-opacity="0"/>
          </radialGradient>
        </defs>
        <rect width="400" height="400" fill="url(#gl-bg)"/>
        <rect width="400" height="400" fill="url(#gl-glow)"/>
        <polygon points="200,56 324,296 76,296" fill="url(#gl-prism)" stroke="rgba(210,248,255,0.6)" stroke-width="1.5"/>
        <polygon points="200,56 262,296 138,296" fill="rgba(255,255,255,0.1)"/>
        <line x1="0" y1="215" x2="400" y2="178" stroke="rgba(180,245,255,0.55)" stroke-width="1.6"/>
        <circle cx="200" cy="196" r="24" fill="rgba(235,252,255,0.85)"/>
        <rect x="28" y="28" width="344" height="344" rx="10" fill="none" stroke="rgba(170,230,255,0.18)"/>
        <text x="200" y="348" text-anchor="middle" fill="rgba(215,245,255,0.86)" font-family="Inter, sans-serif" font-size="13" letter-spacing="7" font-weight="600">REFRACTION</text>
      </svg>`,
    velvet: `
      <svg class="art-svg ${className}" viewBox="0 0 400 400" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <linearGradient id="ve-bg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#071A17"/>
            <stop offset="60%" stop-color="#0F3B32"/>
            <stop offset="100%" stop-color="#1E6B55"/>
          </linearGradient>
          <radialGradient id="ve-orb" cx="42%" cy="38%" r="44%">
            <stop offset="0%" stop-color="#9BF6D0"/>
            <stop offset="60%" stop-color="#34D399" stop-opacity="0.45"/>
            <stop offset="100%" stop-color="#059669" stop-opacity="0"/>
          </radialGradient>
        </defs>
        <rect width="400" height="400" fill="url(#ve-bg)"/>
        <circle cx="176" cy="162" r="142" fill="url(#ve-orb)"/>
        <g fill="none" stroke="rgba(195,255,228,0.36)" stroke-width="1.6">
          <path d="M-20 265 C90 205, 190 325, 420 235"/>
          <path d="M-20 292 C95 232, 200 352, 420 262"/>
          <path d="M-20 319 C100 259, 210 379, 420 289"/>
          <path d="M-20 346 C105 286, 220 406, 420 316"/>
        </g>
        <circle cx="200" cy="176" r="62" fill="rgba(11,36,30,0.45)" stroke="rgba(210,255,235,0.5)" stroke-width="1.5"/>
        <circle cx="200" cy="176" r="14" fill="#A7F3D0"/>
        <text x="36" y="54" fill="rgba(215,255,236,0.75)" font-family="Inter, sans-serif" font-size="11" letter-spacing="4" font-weight="600">MARÉ ALTA</text>
      </svg>`,
    ultraviolet: `
      <svg class="art-svg ${className}" viewBox="0 0 400 400" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <linearGradient id="uv-bg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#130921"/>
            <stop offset="50%" stop-color="#301356"/>
            <stop offset="100%" stop-color="#7B1F68"/>
          </linearGradient>
          <linearGradient id="uv-ring" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#C4B5FD"/>
            <stop offset="100%" stop-color="#F472B6"/>
          </linearGradient>
        </defs>
        <rect width="400" height="400" fill="url(#uv-bg)"/>
        <rect x="64" y="64" width="272" height="272" rx="136" fill="none" stroke="url(#uv-ring)" stroke-width="26" opacity="0.88"/>
        <rect x="116" y="116" width="168" height="168" rx="84" fill="rgba(12,6,22,0.72)" stroke="rgba(255,255,255,0.22)" stroke-width="1.5"/>
        <circle cx="200" cy="200" r="24" fill="#F9A8D4"/>
        <line x1="200" y1="36" x2="200" y2="364" stroke="rgba(255,255,255,0.08)" stroke-width="1"/>
        <text x="36" y="366" fill="rgba(244,210,255,0.82)" font-family="JetBrains Mono, monospace" font-size="11" letter-spacing="3">CASSETTE · 09</text>
      </svg>`,
    amber: `
      <svg class="art-svg ${className}" viewBox="0 0 400 400" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <linearGradient id="am-bg" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stop-color="#261507"/>
            <stop offset="52%" stop-color="#6A3310"/>
            <stop offset="100%" stop-color="#E08A22"/>
          </linearGradient>
        </defs>
        <rect width="400" height="400" fill="url(#am-bg)"/>
        <rect x="52" y="52" width="142" height="296" rx="71" fill="#FDE68A" opacity="0.88"/>
        <rect x="206" y="52" width="142" height="142" rx="28" fill="#1F1208" opacity="0.82"/>
        <circle cx="277" cy="123" r="40" fill="#FB923C"/>
        <rect x="206" y="206" width="142" height="142" rx="71" fill="#F59E0B" opacity="0.55"/>
        <text x="123" y="208" text-anchor="middle" fill="#2A1607" font-family="Inter, sans-serif" font-size="16" font-weight="800" letter-spacing="2">LO-FI</text>
      </svg>`,
    orbital: `
      <svg class="art-svg ${className}" viewBox="0 0 400 400" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <linearGradient id="or-bg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#0D0C1D"/>
            <stop offset="55%" stop-color="#2D1B4E"/>
            <stop offset="100%" stop-color="#9D357A"/>
          </linearGradient>
          <radialGradient id="or-p" cx="35%" cy="32%" r="65%">
            <stop offset="0%" stop-color="#FDE2F3"/>
            <stop offset="38%" stop-color="#F472B6"/>
            <stop offset="100%" stop-color="#3B0764"/>
          </radialGradient>
        </defs>
        <rect width="400" height="400" fill="url(#or-bg)"/>
        <ellipse cx="200" cy="200" rx="164" ry="44" transform="rotate(-18 200 200)" fill="none" stroke="rgba(255,210,238,0.45)" stroke-width="2"/>
        <circle cx="200" cy="200" r="88" fill="url(#or-p)"/>
        <path d="M46 250 A164 44 -18 0 0 354 150" fill="none" stroke="rgba(255,220,242,0.88)" stroke-width="3.2"/>
        <circle cx="316" cy="112" r="5" fill="#FFF"/>
        <circle cx="88" cy="108" r="2.5" fill="#FFF" opacity="0.7"/>
        <circle cx="332" cy="296" r="3" fill="#FFF" opacity="0.6"/>
        <text x="200" y="362" text-anchor="middle" fill="rgba(255,225,244,0.8)" font-family="Inter, sans-serif" font-size="11" letter-spacing="5" font-weight="600">ORBITAL TRANSIT</text>
      </svg>`,
  };
  return map[kind] || map.solstice;
}
