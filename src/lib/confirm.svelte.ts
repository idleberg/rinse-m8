export interface Question {
	title: string;
	message: string;
	/** The label of the button that confirms. */
	primaryAction: string;
	/** The confirming button's accessible name, when its label is shortened. */
	primaryName?: string;
	/** The label of the other answer, focused when the dialog opens, so it is the default. */
	secondaryAction: string;
	/** Checkboxes below the message. The primary action is disabled while none is ticked. */
	options?: Option[];
}

/** A checkbox in the dialog. `pick` resolves the keys of the ticked ones. */
export interface Option<Key extends string = string> {
	key: Key;
	label: string;
	checked: boolean;
	disabled?: boolean;
}

/** Which button closed the dialog, or `undefined` when it was dismissed. */
export type Choice = 'primary' | 'secondary' | undefined;

/** Which button closed the dialog, and the options as they were ticked then. */
interface Answer {
	choice: Choice;
	options: Option[];
}

/** The question `ConfirmDialog` shows, and how it's answered. */
class Confirmation {
	question = $state<Question | null>(null);
	#resolve: ((answer: Answer) => void) | undefined;

	/** Declines a second question rather than replacing the one already showing. */
	ask(question: Question): Promise<Answer> {
		if (this.question) {
			return Promise.resolve({ choice: undefined, options: [] });
		}

		this.question = question;

		return new Promise((resolve) => {
			this.#resolve = resolve;
		});
	}

	answer(choice?: Choice) {
		this.#resolve?.({ choice, options: $state.snapshot(this.question?.options) ?? [] });
		this.#resolve = undefined;
		this.question = null;
	}
}

export const confirmation = new Confirmation();

/** Resolves which action button closed the dialog, or `undefined` on `[×]` or Esc. */
export async function choose(question: Question) {
	return (await confirmation.ask(question)).choice;
}

/** Resolves `true` only when the primary action closes the dialog, and `false` otherwise. */
export async function confirm(question: Question) {
	return (await choose(question)) === 'primary';
}

/** Resolves the keys of the options ticked when the primary action closes the dialog, and `undefined` otherwise. */
export async function pick<Key extends string>(question: Question & { options: Option<Key>[] }) {
	const { choice, options } = await confirmation.ask(question);

	return choice === 'primary'
		? options.filter((o) => o.checked).map((o) => o.key as Key)
		: undefined;
}
