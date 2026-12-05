// Ported from OpenTune (GPL-3.0): web/app/src/pages/settingsStyles.ts. Modified for Spotibai, 2026-12-05.
/* Grouped inset rows, the settings idiom. */

const row = 'relative flex items-center justify-between px-4 py-[13px] type-title-3 hairline-[16px]';

export const settingsUi = {
	body: 'mx-(--body-gutter) mt-5 mb-10 max-w-[640px]',
	group: 'overflow-hidden rounded-[18px] bg-quinary',
	sectionHeader: 'mx-4 mt-7 mb-2 type-body-emphasized text-secondary',
	footer: 'mx-4 mt-2 max-w-[64ch] type-body-tall text-secondary text-pretty',
	row,
	/** A row holding a switch, a select or a field: the whole row is its label. */
	controlRow: `${row} cursor-pointer gap-4`,
	rowText: 'flex min-w-0 flex-col gap-0.5',
	rowDetail: 'type-callout text-secondary',
	/** A row that opens a page of its own. */
	linkRow: `${row} w-full cursor-pointer gap-4 text-start active:bg-quaternary`,
	chevron: 'flex-none text-tertiary',
	value: 'inline-flex min-w-0 items-center gap-1.5 text-right type-body-reduced text-secondary',
	inlineButton: 'rounded-[12px] bg-quaternary px-2.5 py-[3px] type-callout-emphasized text-primary disabled:opacity-50',
	switch: [
		// The accent colour when on, the knob growing a touch as it does.
		'relative h-[26px] w-[44px] flex-none cursor-pointer appearance-none rounded-[13px] bg-quaternary transition-[background-color] duration-200 checked:bg-key-bg',
		'after:absolute after:top-[3px] after:left-[3px] after:size-5 after:rounded-full after:bg-white after:shadow-[0_1px_3px_rgb(0_0_0/0.3)] after:transition-[translate,scale] after:duration-250 after:ease-(--ot-ease-settle) checked:after:translate-x-[18px] active:after:scale-x-110'
	].join(' ')
};
