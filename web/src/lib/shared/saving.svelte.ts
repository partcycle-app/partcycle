/** Why something was not saved, in a sentence to show, or null if it was. */
type Failure = string | null;

/**
 * What a form or a button shows while it saves: that it is busy, and why it
 * did not work. One at a time: while it runs, another try does nothing.
 */
export class Saving {
	busy = $state(false);
	failure = $state<string | null>(null);

	/** Does `work`, and is free again after it. Says whether it worked. */
	async run(work: () => Promise<Failure>): Promise<boolean> {
		const done = await this.submit(work);
		if (done) {
			this.busy = false;
		}
		return done;
	}

	/**
	 * For a form that closes once it is saved: it stays busy then, or a slow
	 * page behind it would leave time to save twice.
	 */
	async submit(work: () => Promise<Failure>): Promise<boolean> {
		if (this.busy) {
			return false;
		}
		this.busy = true;
		this.failure = null;
		let done = false;
		try {
			this.failure = await work();
			done = this.failure === null;
		} finally {
			if (!done) {
				this.busy = false;
			}
		}
		return done;
	}
}
