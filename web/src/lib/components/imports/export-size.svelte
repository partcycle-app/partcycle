<!-- What to do with a Strava export that is too large. -->
<script lang="ts">
	let {
		maxSize
	}: {
		/** "1 GB", `null` if not known. */
		maxSize: string | null;
	} = $props();
</script>

<p class="px-4 text-small text-muted-foreground">
	{maxSize === null ? '' : `The ZIP can be up to ${maxSize}.`}
	If yours is too large, delete the “media” folder from it. It holds your photos and videos, takes up
	most of the space, and we don’t need it.
</p>
