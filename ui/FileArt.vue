<template>
  <svg class="art" viewBox="0 0 280 172" fill="none" aria-hidden="true">
    <defs>
      <linearGradient id="back" x2=".9" y2="1">
        <stop stop-color="#87d6ff" />
        <stop offset=".25" stop-color="#438de9" />
        <stop offset="1" stop-color="#0e3585" />
      </linearGradient>
      <linearGradient id="sheet" x2=".3" y2="1">
        <stop stop-color="#e6f4ff" />
        <stop offset=".86" stop-color="#76b6fc" />
      </linearGradient>
      <linearGradient id="front" x1=".2" y1="0" x2=".65" y2="1">
        <stop stop-color="#7bcaff" />
        <stop offset=".45" stop-color="#479dfa" />
        <stop offset="1" stop-color="#2050c3" />
      </linearGradient>
      <linearGradient id="glass" x1="0" y1="0" x2=".85" y2="1">
        <stop stop-color="#dcfaff" />
        <stop offset=".48" stop-color="#92d9ff" />
        <stop offset="1" stop-color="#4487ea" />
      </linearGradient>
      <linearGradient id="shield" x2=".74" y2="1">
        <stop stop-color="#357bd2" />
        <stop offset="1" stop-color="#0a2359" />
      </linearGradient>
      <radialGradient id="ground">
        <stop stop-color="#050f22" stop-opacity=".85" />
        <stop offset="1" stop-color="#050f22" stop-opacity="0" />
      </radialGradient>
    </defs>
    <ellipse cx="145" cy="152" rx="95" ry="14" fill="url(#ground)" />
    <g stroke="#74bdff" stroke-width="1" stroke-dasharray="3 7" opacity=".4">
      <circle cx="140" cy="89" r="85" />
      <ellipse cx="140" cy="98" rx="121" ry="41" transform="rotate(-16 140 98)" />
    </g>
    <g fill="#a5daff">
      <path
        d="m51 44 2 7 6 2-6 2-2 7-2-7-6-2 6-2zM224 48l1.5 5.5L231 55l-5.5 1.5L224 62l-1.5-5.5L217 55l5.5-1.5z"
      />
      <circle cx="243" cy="93" r="2" />
      <circle cx="89" cy="23" r="2.1" />
      <circle cx="43" cy="126" r="1.5" />
    </g>
    <g transform="rotate(-7 135 93)">
      <path
        d="M68 57Q68 46 79 46H111Q116 46 120 51L127 58H187Q197 58 197 69V132Q197 144 185 144H80Q68 144 68 132Z"
        fill="url(#back)"
        stroke="#82c7ff"
        stroke-width="1.5"
      />
      <rect
        x="83"
        y="58"
        width="100"
        height="70"
        rx="6"
        transform="rotate(-12 83 58)"
        fill="#5397eb"
        stroke="#abd6ff"
      />
      <rect
        x="85"
        y="60"
        width="98"
        height="74"
        rx="7"
        transform="rotate(-6 85 60)"
        fill="url(#sheet)"
        stroke="#fff"
      />
      <path d="m96 68 44-5m-43 12 67-7" stroke="#73a6ee" stroke-width="3" stroke-linecap="round" />
      <path
        d="M68 135 58 81Q56 72 66 72H184Q192 72 194 82L203 131Q205 145 192 145H81Q70 145 68 135Z"
        fill="url(#front)"
        stroke="#90d5ff"
        stroke-width="1.5"
      />
      <path d="M62 81Q62 76 69 76H187" stroke="#bce6ff" stroke-linecap="round" opacity=".7" />
      <path d="M80 130h22" stroke="#a9dcff" stroke-width="3" stroke-linecap="round" opacity=".65" />
    </g>
    <path
      d="m184 84 33 12v18q0 26-33 42-33-16-33-42V96z"
      fill="url(#glass)"
      stroke="#d3f0ff"
      stroke-width="1.3"
    />
    <path d="m184 90 28 10v14q0 22-28 36-28-14-28-36v-14z" fill="url(#shield)" />
    <path d="m184 90 28 10v14q0 22-28 36z" fill="#3a82da" opacity=".32" />
    <g v-if="!open">
      <path d="M176 116v-5a8 8 0 0 1 16 0v5" stroke="#e6f8ff" stroke-width="4" />
      <rect x="171" y="114" width="26" height="20" rx="5" fill="#edfaff" />
      <path d="M184 122v5" stroke="#2050aa" stroke-linecap="round" stroke-width="4" />
    </g>
    <path
      v-else
      d="m172 119 8 8 16-18"
      stroke="#ccfcff"
      stroke-width="5"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  </svg>
</template>
<script setup lang="ts">
defineProps<{ open: boolean }>()
</script>
