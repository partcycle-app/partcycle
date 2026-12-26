/** Id of an option in the list `list`, for `aria-activedescendant` of its field. */
export function optionId(list: string, index: number): string {
	return `${list}-${String(index)}`;
}
