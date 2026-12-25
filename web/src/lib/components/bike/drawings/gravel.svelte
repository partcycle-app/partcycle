<!-- Generic gravel side view, generated from the hi-fi canvas drawing. Decorative. -->
<svelte:options namespace="svg" />

<script lang="ts">
	import type { Snippet } from 'svelte';

	/** `behind` is drawn over the wheels but below the frame. */
	let { behind }: { behind?: Snippet } = $props();
</script>

<circle
	cx="150"
	cy="254"
	r="117.5"
	stroke="var(--token-color-illustration-component)"
	stroke-width="13"
/><circle
	cx="150"
	cy="254"
	r="102.5"
	stroke="var(--token-color-illustration-rim)"
	stroke-width="17"
/><path
	d="M157 254.0L239.8 226.2M156.8 255.8L229.6 304.1M156.1 257.5L241.7 274.8M154.9 258.9L193.9 337.1M153.5 260.1L219 317.9M151.8 260.8L146.4 347.9M150 261.0L177.8 343.8M148.2 260.8L99.9 333.6M146.5 260.1L129.2 345.7M145.1 258.9L66.9 297.9M143.9 257.5L86.1 323.0M143.2 255.8L56.1 250.4M143 254.0L60.2 281.8M143.2 252.2L70.4 203.9M143.9 250.5L58.3 233.2M145.1 249.1L106.1 170.9M146.5 247.9L81 190.1M148.2 247.2L153.6 160.1M150 247.0L122.2 164.2M151.8 247.2L200.1 174.4M153.5 247.9L170.8 162.3M154.9 249.1L233.1 210.1M156.1 250.5L213.9 185.0M156.8 252.2L243.9 257.6"
	stroke="var(--token-color-illustration-rim)"
	stroke-width="1.4"
/><circle cx="150" cy="254" r="7" fill="var(--token-color-illustration-component)" /><circle
	cx="540"
	cy="254"
	r="117.5"
	stroke="var(--token-color-illustration-component)"
	stroke-width="13"
/><circle
	cx="540"
	cy="254"
	r="102.5"
	stroke="var(--token-color-illustration-rim)"
	stroke-width="17"
/><path
	d="M547 254.0L629.8 226.2M546.8 255.8L619.6 304.1M546.1 257.5L631.7 274.8M544.9 258.9L583.9 337.1M543.5 260.1L609 317.9M541.8 260.8L536.4 347.9M540 261.0L567.8 343.8M538.2 260.8L489.9 333.6M536.5 260.1L519.2 345.7M535.1 258.9L456.9 297.9M533.9 257.5L476.1 323.0M533.2 255.8L446.1 250.4M533 254.0L450.2 281.8M533.2 252.2L460.4 203.9M533.9 250.5L448.3 233.2M535.1 249.1L496.1 170.9M536.5 247.9L471 190.1M538.2 247.2L543.6 160.1M540 247.0L512.2 164.2M541.8 247.2L590.1 174.4M543.5 247.9L560.8 162.3M544.9 249.1L623.1 210.1M546.1 250.5L603.9 185.0M546.8 252.2L633.9 257.6"
	stroke="var(--token-color-illustration-rim)"
	stroke-width="1.4"
/><circle cx="540" cy="254" r="7" fill="var(--token-color-illustration-component)" /><circle
	cx="150"
	cy="254"
	r="122"
	stroke="var(--token-color-illustration-component)"
	stroke-width="3"
	stroke-dasharray="2.5 3.5"
/><circle
	cx="540"
	cy="254"
	r="122"
	stroke="var(--token-color-illustration-component)"
	stroke-width="3"
	stroke-dasharray="2.5 3.5"
/><circle
	cx="540"
	cy="254"
	r="26"
	stroke="var(--token-color-illustration-component)"
	stroke-width="7"
/><circle cx="150" cy="254" r="28" fill="var(--token-color-illustration-component)" /><circle
	cx="150"
	cy="254"
	r="22"
	stroke="var(--token-color-illustration-rim)"
	stroke-width="1.5"
/><circle
	cx="150"
	cy="254"
	r="16"
	stroke="var(--token-color-illustration-rim)"
	stroke-width="1.5"
/><circle
	cx="150"
	cy="254"
	r="10"
	stroke="var(--token-color-illustration-rim)"
	stroke-width="1.5"
/><path
	d="M310 251 L152 226 M310 313 L142.9 313.2"
	stroke="var(--token-color-illustration-component)"
	stroke-width="4"
/>{@render behind?.()}<line
	stroke-linecap="round"
	x1="154"
	y1="250"
	x2="276.2"
	y2="160"
	stroke="var(--token-color-illustration-frame)"
	stroke-width="12"
/><line
	stroke-linecap="round"
	x1="154"
	y1="257"
	x2="310"
	y2="282"
	stroke="var(--token-color-illustration-frame)"
	stroke-width="14"
/><line
	stroke-linecap="butt"
	x1="257.9"
	y1="94"
	x2="308"
	y2="282"
	stroke="var(--token-color-illustration-frame)"
	stroke-width="18"
/><line
	stroke-linecap="butt"
	x1="266"
	y1="103"
	x2="455"
	y2="82"
	stroke="var(--token-color-illustration-frame)"
	stroke-width="17"
/><line
	stroke-linecap="butt"
	x1="465"
	y1="108"
	x2="316"
	y2="276"
	stroke="var(--token-color-illustration-frame)"
	stroke-width="24"
/><line
	stroke-linecap="butt"
	x1="452"
	y1="64"
	x2="469"
	y2="118"
	stroke="var(--token-color-illustration-frame)"
	stroke-width="20"
/><path
	d="M457 114 L482 112 L546 254 L534 256 Z"
	fill="var(--token-color-illustration-frame)"
	stroke="var(--token-color-illustration-frame)"
	stroke-width="3"
	stroke-linejoin="round"
/><circle cx="540" cy="254" r="6" fill="var(--token-color-illustration-component)" /><rect
	x="510"
	y="230"
	width="12"
	height="18"
	rx="3"
	fill="var(--token-color-illustration-component)"
	transform="rotate(20 516 239)"
/><g transform="translate(154 260) scale(0.85) translate(-176 -264)">
	<path
		d="M162 264 L184 269 L183 288 L154 297 L148 284 Z"
		fill="var(--token-color-illustration-component)"
		stroke="var(--token-color-illustration-component)"
		stroke-width="4"
		stroke-linejoin="round"
	/><line
		stroke-linecap="round"
		x1="172"
		y1="290"
		x2="163"
		y2="316"
		stroke="var(--token-color-illustration-component)"
		stroke-width="12"
	/><circle cx="163" cy="316" r="12" fill="var(--token-color-illustration-component)" /><circle
		cx="172"
		cy="290"
		r="5"
		stroke="var(--token-color-illustration-rim)"
		stroke-width="2.5"
	/><circle
		cx="163"
		cy="316"
		r="8"
		stroke="var(--token-color-illustration-rim)"
		stroke-width="3"
	/><circle cx="163" cy="316" r="2.5" fill="var(--token-color-illustration-rim)" />
</g><circle cx="150" cy="254" r="6" fill="var(--token-color-illustration-component)" /><line
	stroke-linecap="butt"
	x1="242.4"
	y1="38"
	x2="257.9"
	y2="94"
	stroke="var(--token-color-illustration-component)"
	stroke-width="15"
/><g transform="translate(3.2 0)">
	<path
		d="M238 38 L257 37 L269 29"
		stroke="var(--token-color-illustration-component)"
		stroke-width="3"
	/><path
		d="M197 24 C197 20 202 20 210 20 L232 22 L270 22 C282 23 290 24 290 27 C290 30 284 30 276 29 L255 29 C246 30 240 34 236 39 L232 39 C225 35 215 30 205 28 C199 27 197 26 197 24 Z"
		fill="var(--token-color-illustration-component)"
	/>
</g><g transform="translate(-8 -16)">
	<line
		stroke-linecap="butt"
		x1="460"
		y1="80"
		x2="454"
		y2="60"
		stroke="var(--token-color-illustration-component)"
		stroke-width="13"
	/><path
		d="M450 66 L530 60"
		stroke="var(--token-color-illustration-component)"
		stroke-width="8"
	/><path
		d="M530 60 C550 64 548 94 518 98 L474 100"
		stroke="var(--token-color-illustration-component)"
		stroke-width="8"
	/><path
		d="M524 64 L533 50 Q540 43 547 48 L551 57 Q554 72 553 93 L547 94 Q545 74 539 66 Z"
		fill="var(--token-color-illustration-component)"
		stroke="var(--token-color-illustration-component)"
		stroke-width="2"
		stroke-linejoin="round"
	/>
</g><circle cx="310" cy="282" r="31" fill="var(--token-color-illustration-component)" /><circle
	cx="310"
	cy="282"
	r="31"
	stroke="var(--token-color-illustration-component)"
	stroke-width="2"
	stroke-dasharray="2 2.5"
/><circle
	cx="310"
	cy="282"
	r="10"
	stroke="var(--token-color-illustration-frame)"
	stroke-width="2"
	stroke-dasharray="3 3"
/><path
	d="M310 276 L382 292 L383 301 L310 288 Z"
	fill="var(--token-color-illustration-frame)"
	stroke="var(--token-color-illustration-frame)"
	stroke-width="2"
	stroke-linejoin="round"
/><rect
	x="374"
	y="293"
	width="20"
	height="8"
	rx="2"
	fill="var(--token-color-illustration-component)"
/>
