// Ported from OpenTune (GPL-3.0): web/app/src/lib/platform.ts. Modified for Spotibai, 2026-12-05.

/** A phone or tablet (the Android app's WebView included), from the browser's own report. */
export function isMobileBrowser(): boolean {
	const uaData = (navigator as Navigator & { userAgentData?: { mobile?: boolean } }).userAgentData;
	if (typeof uaData?.mobile === 'boolean') return uaData.mobile;
	return /Android|iPhone|iPad|iPod|Mobile/i.test(navigator.userAgent);
}
