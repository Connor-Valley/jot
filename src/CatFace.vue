<template>
  <svg viewBox="150 240 724 560" aria-hidden="true">
    <path
      fill="var(--cat)"
      d="M150 960C150 800 206 700 212 560L216 306C216 260 252 248 284 278L408 408C474 390 550 390 616 408L740 278C772 248 808 260 808 306L812 560C818 700 874 800 874 960Z"
    />
    <g v-for="eye in ['translate(372 640)', 'translate(652 640) scale(-1 1)']" :key="eye" :transform="eye">
      <path fill="var(--cat-eyes)" d="M-92-22C-50-84 50-76 88 26C40 62-60 58-92-22Z" />
      <ellipse fill="var(--cat)" cx="4" cy="-4" rx="19" ry="50" />
    </g>
  </svg>
</template>
