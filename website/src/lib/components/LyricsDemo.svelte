<script lang="ts">
	interface LyricLine {
		delay: number;
		words: { text: string; delay: number }[];
	}

	const LYRICS: LyricLine[] = [
		{
			delay: 0.0,
			words: [
				{ text: 'Turn ', delay: 0.0 },
				{ text: 'it ', delay: 0.28 },
				{ text: 'up, ', delay: 0.56 },
				{ text: 'let ', delay: 0.84 },
				{ text: 'the ', delay: 1.12 },
				{ text: 'evening ', delay: 1.4 },
				{ text: 'glow', delay: 1.68 }
			]
		},
		{
			delay: 2.4,
			words: [
				{ text: 'Every ', delay: 2.4 },
				{ text: 'street ', delay: 2.68 },
				{ text: 'is ', delay: 2.96 },
				{ text: 'a ', delay: 3.24 },
				{ text: 'melody', delay: 3.52 }
			]
		},
		{
			delay: 4.8,
			words: [
				{ text: 'Sing ', delay: 4.8 },
				{ text: 'it ', delay: 5.08 },
				{ text: 'back ', delay: 5.36 },
				{ text: 'so ', delay: 5.64 },
				{ text: 'the ', delay: 5.92 },
				{ text: 'whole ', delay: 6.2 },
				{ text: 'town ', delay: 6.48 },
				{ text: 'knows', delay: 6.76 }
			]
		},
		{
			delay: 7.2,
			words: [
				{ text: 'This ', delay: 7.2 },
				{ text: 'one ', delay: 7.48 },
				{ text: 'is ', delay: 7.76 },
				{ text: 'yours, ', delay: 8.04 },
				{ text: 'and ', delay: 8.32 },
				{ text: 'it ', delay: 8.6 },
				{ text: 'plays ', delay: 8.88 },
				{ text: 'free', delay: 9.16 }
			]
		}
	];
</script>

<section class="section" id="features" aria-labelledby="features-title">
	<div class="wrap chapter">
		<p class="karaoke" aria-label="Four lines of a song, each word lighting up as it is sung">
			{#each LYRICS as line (line.delay)}
				<span class="kl" style="--l:{line.delay}s">
					{#each line.words as word (word.delay)}
						<span class="kw" style="--t:{word.delay}s">{word.text}<i aria-hidden="true">{word.text}</i></span>
					{/each}
				</span>
			{/each}
		</p>
		<div class="chapter-copy reveal">
			<h2 id="features-title">Lyrics that keep time.</h2>
			<p>
				Line-by-line and word-by-word synced lyrics in LRC and TTML, with customizable source priority,
				large-text mode, and local caching.
			</p>
			<ul class="sources" aria-label="Supported lyrics formats and sources">
				<li>LRC</li>
				<li>TTML</li>
				<li>Source priority</li>
				<li>Local cache</li>
			</ul>
		</div>
	</div>
</section>
