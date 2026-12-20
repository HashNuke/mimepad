// Regenerate the README banner from the repository root with Node.js.
//   node scripts/art/sketchbook.mjs > src/branding/mimepad.svg

// The notebook mark from Brand in frontend/src/Controls.tsx, on its 32-unit grid.
const notebook = `  <g transform="translate(462 43) scale(3.14)">
    <path d="M3 9Q3 6 6 5L22 1V22L6 27Q3 28 3 25Z" fill="#9875fa"/>
    <path d="M6 9Q6 6 9 6H25Q29 6 29 10V25Q29 29 25 29H10Q6 29 6 25Z" fill="#6641da"/>
    <path d="M11 22V13L17.5 19L24 13V22" stroke="white" fill="none" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>
  </g>`;

// The original lettering is 605 units wide with a cap height of 100.
// Center it to the right of the notebook, compensating for the italic slant.
const scale = 0.64;
const tilt = -6;
const x = (775 - (605 / 2 + 48 * Math.tan(tilt * Math.PI / 180)) * scale).toFixed(2);
const y = (90 - 48 * scale).toFixed(2);
const lettering = `  <g transform="translate(${x} ${y}) scale(${scale}) skewX(${tilt})" fill="#f4f3fc" fill-rule="evenodd">
    <path d="M0 100V0h27l29 68L85 0h27v100H91V34L64 99H48L21 34v66Z"/>
    <path d="M126 26h21v74h-21Z"/>
    <circle cx="136.5" cy="5.8" r="11.4" fill="#c5afff"/>
    <path d="M160 100V26h20v10c4-8 12-12 22-12 11 0 18 5 22 13 5-9 14-13 25-13 16 0 25 10 25 27v49h-20V56c0-9-4-14-13-14s-14 6-14 15v43h-20V56c0-9-4-14-13-14s-14 6-14 15v43Z"/>
    <path d="M357 68h-53c1 11 7 17 18 17 8 0 13-3 15-8h20c-4 16-17 25-36 25-23 0-38-15-38-39 0-23 15-39 38-39 24 0 37 17 36 40Zm-53-13h33c-1-9-7-15-16-15s-15 6-17 15Z"/>
    <g transform="translate(0)">
      <path d="M369 0h42c23 0 36 13 36 34s-13 34-36 34h-20v32h-22Zm22 18v32h18c10 0 16-5 16-16s-6-16-16-16Z"/>
      <path d="M450 79c0-15 11-22 31-23l18-1v-4c0-7-5-11-13-11-8 0-13 3-14 9h-20c1-15 14-25 35-25 20 0 32 10 32 27v49h-19V90c-4 8-13 12-24 12-16 0-26-9-26-23Zm49-11-15 1c-9 1-13 4-13 9s4 9 11 9c10 0 17-6 17-15Z"/>
      <path d="M528 63c0-24 13-39 32-39 11 0 19 5 24 13V-3h21v103h-20V89c-5 9-14 13-25 13-19 0-32-15-32-39Zm21 0c0 13 7 21 18 21 10 0 17-8 17-21s-7-21-17-21c-11 0-18 8-18 21Z"/>
    </g>
  </g>`;

process.stdout.write(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1440 180" width="1440" height="180" role="img" aria-labelledby="name">
  <title id="name">MimePad</title>
  <desc>The violet MimePad notebook beside the wordmark, with a drawn arrow, dotted paper and a sketched cube.</desc>
  <defs>
    <pattern id="grid" width="24" height="24" x="0" y="6" patternUnits="userSpaceOnUse">
      <circle cx="12" cy="12" r="1.75" fill="#c6bbfa"/>
    </pattern>
    <linearGradient id="fade">
      <stop stop-color="white" stop-opacity=".04"/>
      <stop offset=".44" stop-color="white" stop-opacity=".38"/>
      <stop offset=".74" stop-color="white" stop-opacity=".29"/>
      <stop offset="1" stop-color="white" stop-opacity="0"/>
    </linearGradient>
    <mask id="vignette" x="0" y="0" width="515" height="180" maskUnits="userSpaceOnUse">
      <rect width="515" height="180" fill="url(#fade)"/>
    </mask>
    <rect id="paper" width="515" height="180" fill="url(#grid)" mask="url(#vignette)"/>
  </defs>
  <rect width="1440" height="180" rx="20" fill="#14151c"/>
  <use href="#paper"/>
  <use href="#paper" transform="translate(1440) scale(-1 1)"/>
  <g stroke-linecap="round" stroke-linejoin="round" fill="none">
    <g transform="translate(-40)" stroke="#c1affc" stroke-width="4.3">
      <path d="M151 121C191 124 240 86 237 56C235 34 205 45 204 75C204 117 248 145 305 105Q376 52 433 78"/>
      <path d="M403 54Q416 66 437 79Q418 84 400 98"/>
    </g>
    <g transform="translate(1184 89) rotate(9)" stroke="#c1affc" stroke-width="3.9">
      <path d="M-58-24Q-36-35-5-55Q28-41 56-30L55 28Q29 42 3 57Q-27 44-56 34Z"/>
      <path d="M-57-24Q-26-12 1 1Q27-13 57-30M1 1L3 56"/>
      <path d="M-5-52L-3 7L53 27M-3 7L-54 34" stroke-width="2.4" stroke-dasharray="6 8" opacity=".62"/>
      <path d="M70-41L84-53M74-29L96-32M58-50L63-69" stroke="#ffba8d" stroke-width="4.5"/>
    </g>
    <path d="M810 139Q894 127 974 132Q939 133 903 140" stroke="#ffba8d" stroke-width="4.2"/>
  </g>
${notebook}
${lettering}
</svg>
`);
