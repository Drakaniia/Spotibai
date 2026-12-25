<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Copy from '@lucide/svelte/icons/copy';
	import Crown from '@lucide/svelte/icons/crown';
	import LogOut from '@lucide/svelte/icons/log-out';
	import Send from '@lucide/svelte/icons/send';
	import UserMinus from '@lucide/svelte/icons/user-minus';
	import Users from '@lucide/svelte/icons/users';
	import X from '@lucide/svelte/icons/x';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import type { TogetherPhase } from '$lib/ipc';
	import { formatRoomCode, together } from '$lib/state/together.svelte';

	const PHASE_LABEL: Record<TogetherPhase, string> = {
		connecting: 'Connecting to relays…',
		finding: 'Looking for the host…',
		waiting: 'Waiting for the host to let you in…',
		live: 'Listening together',
		lost: 'Lost touch with the host. Trying again…',
		ended: 'The room has ended'
	};

	let name = $state(together.savedName);
	let codeInput = $state('');
	let chatDraft = $state('');
	let copied = $state(false);

	const view = $derived(together.view);

	async function copyCode(raw: string) {
		try {
			await navigator.clipboard.writeText(formatRoomCode(raw));
			copied = true;
			setTimeout(() => (copied = false), 1800);
		} catch {
			// Clipboard unavailable.
		}
	}

	function submitChat() {
		if (!chatDraft.trim()) return;
		together.sendChat(chatDraft);
		chatDraft = '';
	}
</script>

<PageTitle title="Listen Together" />

<div class="{settingsUi.body} pb-10">
	{#if !view}
		<p class="mb-5 type-body-tall text-secondary">
			Play the same music as your friends, in step, across Spotibai and OpenTune. Everyone streams from their own device; only playback state travels, encrypted with the room code over public relays.
		</p>

		<section class="{settingsUi.group} p-4">
			<label class="mb-1.5 block type-callout-emphasized text-secondary" for="together-name">Your name</label>
			<input
				id="together-name"
				type="text"
				maxlength="30"
				bind:value={name}
				placeholder="How others see you"
				class="w-full rounded-[12px] bg-quaternary px-3 py-2.5 type-body text-primary placeholder:text-tertiary focus:outline-none"
			/>
		</section>

		<h2 class={settingsUi.sectionHeader}>Start a room</h2>
		<section class="{settingsUi.group} flex flex-wrap items-center justify-between gap-3 p-4">
			<span class="type-body text-secondary">Others follow what you play. You choose whether they can control it.</span>
			<button
				type="button"
				disabled={together.busy}
				onclick={() => void together.createRoom(name)}
				class="ot-press flex-none rounded-full bg-key px-5 py-2 type-body-emphasized text-white disabled:opacity-45"
			>
				{together.busy ? 'Starting…' : 'Start a room'}
			</button>
		</section>

		<h2 class={settingsUi.sectionHeader}>Join a room</h2>
		<form
			class="{settingsUi.group} flex gap-3 p-4"
			onsubmit={(e) => {
				e.preventDefault();
				void together.joinRoom(codeInput, name);
			}}
		>
			<input
				type="text"
				bind:value={codeInput}
				placeholder="K7QX-M2PA-9DTE or invite link"
				aria-label="Room code"
				class="min-w-0 flex-1 rounded-[12px] bg-quaternary px-3 py-2.5 type-body uppercase tracking-[0.08em] text-primary placeholder:normal-case placeholder:tracking-normal placeholder:text-tertiary focus:outline-none"
			/>
			<button
				type="submit"
				disabled={together.busy || !codeInput.trim()}
				class="ot-press flex-none rounded-full bg-key px-5 py-2 type-body-emphasized text-white disabled:opacity-45"
			>
				{together.busy ? 'Joining…' : 'Join'}
			</button>
		</form>

		{#if together.error}
			<p role="alert" class="mt-3 type-callout text-red">{together.error}</p>
		{/if}
	{:else}
		<section class="{settingsUi.group} flex flex-col gap-3 p-5">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div>
					<p class="type-callout-emphasized text-key">{PHASE_LABEL[view.phase]}</p>
					<p class="mt-1 font-mono text-2xl font-bold tracking-[0.12em] text-primary">
						{formatRoomCode(view.code)}
					</p>
					<p class="mt-0.5 type-caption text-tertiary">
						{view.relays} {view.relays === 1 ? 'relay' : 'relays'} connected
						{#if view.hostPrivate} · Host is playing a private or radio track{/if}
					</p>
				</div>
				<div class="flex items-center gap-2">
					<button
						type="button"
						onclick={() => void copyCode(view.code)}
						class="ot-press inline-flex items-center gap-1.5 rounded-full bg-quaternary px-4 py-2 type-callout-emphasized text-primary"
					>
						{#if copied}<Check size={15} /> Copied{:else}<Copy size={15} /> Copy code{/if}
					</button>
					<button
						type="button"
						onclick={() => void together.leaveRoom()}
						class="ot-press inline-flex items-center gap-1.5 rounded-full bg-red/15 px-4 py-2 type-callout-emphasized text-red"
					>
						<LogOut size={15} />
						{view.hosting ? 'End room' : 'Leave'}
					</button>
				</div>
			</div>
			{#if view.endedReason}
				<p class="type-callout text-secondary">{view.endedReason}</p>
			{/if}
		</section>

		{#if view.hosting && view.requests.length > 0}
			<h2 class={settingsUi.sectionHeader}>Waiting to join</h2>
			<section class="{settingsUi.group} divide-y divide-white/5">
				{#each view.requests as req (req.id)}
					<div class="flex items-center justify-between gap-3 px-4 py-3">
						<span class="truncate type-body-emphasized text-primary">{req.name}</span>
						<div class="flex items-center gap-2">
							<button
								type="button"
								onclick={() => together.approve(req.id)}
								class="ot-press inline-flex items-center gap-1 rounded-full bg-key px-3.5 py-1.5 type-callout-emphasized text-white"
							>
								<Check size={14} /> Admit
							</button>
							<button
								type="button"
								onclick={() => together.reject(req.id)}
								class="ot-press inline-flex items-center gap-1 rounded-full bg-quaternary px-3 py-1.5 type-callout-emphasized text-secondary"
							>
								<X size={14} /> Deny
							</button>
						</div>
					</div>
				{/each}
			</section>
		{/if}

		{#if view.hosting}
			<h2 class={settingsUi.sectionHeader}>Host controls</h2>
			<section class="{settingsUi.group} divide-y divide-white/5">
				<label class="flex cursor-pointer items-center justify-between gap-3 px-4 py-3">
					<div>
						<p class="type-body-emphasized text-primary">Ask before joining</p>
						<p class="type-callout text-secondary">Approve each friend before they enter the room.</p>
					</div>
					<input
						type="checkbox"
						checked={view.askToJoin}
						onchange={(e) => together.setAskToJoin(e.currentTarget.checked)}
						class="size-5 accent-[var(--keyColor)]"
					/>
				</label>
				<label class="flex cursor-pointer items-center justify-between gap-3 px-4 py-3">
					<div>
						<p class="type-body-emphasized text-primary">Let guests control playback</p>
						<p class="type-callout text-secondary">Allow everyone in the room to pause, skip, and seek.</p>
					</div>
					<input
						type="checkbox"
						checked={view.open}
						onchange={(e) => together.setOpen(e.currentTarget.checked)}
						class="size-5 accent-[var(--keyColor)]"
					/>
				</label>
			</section>
		{/if}

		<h2 class={settingsUi.sectionHeader}>
			<span class="inline-flex items-center gap-1.5"><Users size={14} /> In the room ({view.members.length})</span>
		</h2>
		<section class="{settingsUi.group} divide-y divide-white/5">
			{#each view.members as m (m.id)}
				<div class="flex items-center justify-between gap-3 px-4 py-2.5">
					<div class="flex min-w-0 items-center gap-2">
						{#if m.host}<Crown size={15} class="flex-none text-key" />{/if}
						<span class="truncate type-body text-primary">
							{m.name}{#if m.id === view.myId} <span class="text-tertiary">(you)</span>{/if}
						</span>
					</div>
					{#if view.hosting && !m.host}
						<button
							type="button"
							aria-label="Remove {m.name}"
							onclick={() => together.removeMember(m.id)}
							class="ot-press grid size-8 place-items-center rounded-full text-secondary hover:bg-quaternary hover:text-red"
						>
							<UserMinus size={15} />
						</button>
					{/if}
				</div>
			{/each}
		</section>

		<h2 class={settingsUi.sectionHeader}>Room chat</h2>
		<section class="{settingsUi.group} flex flex-col overflow-hidden">
			<div class="flex max-h-64 flex-col gap-2 overflow-y-auto overscroll-none p-4">
				{#each view.chat as line, idx (`${line.at}-${idx}`)}
					{#if line.system}
						<p class="text-center type-caption text-tertiary">{line.text}</p>
					{:else}
						<div class="flex flex-col {line.mine ? 'items-end' : 'items-start'}">
							{#if !line.mine}
								<span class="mb-0.5 type-caption text-tertiary">{line.name}</span>
							{/if}
							<span
								class="max-w-[80%] rounded-[14px] px-3 py-1.5 type-body {line.mine
									? 'bg-key text-white'
									: 'bg-quaternary text-primary'}"
							>
								{line.text}
							</span>
						</div>
					{/if}
				{:else}
					<p class="text-center type-callout text-tertiary">No messages yet.</p>
				{/each}
			</div>
			<form
				class="flex gap-2 border-t border-white/5 p-3"
				onsubmit={(e) => {
					e.preventDefault();
					submitChat();
				}}
			>
				<input
					type="text"
					maxlength="300"
					bind:value={chatDraft}
					placeholder="Say something…"
					aria-label="Room chat message"
					class="min-w-0 flex-1 rounded-full bg-quaternary px-3.5 py-2 type-body text-primary placeholder:text-tertiary focus:outline-none"
				/>
				<button
					type="submit"
					disabled={!chatDraft.trim() || view.phase === 'ended'}
					aria-label="Send message"
					class="ot-press grid size-9 flex-none place-items-center rounded-full bg-key text-white disabled:opacity-40"
				>
					<Send size={16} />
				</button>
			</form>
		</section>
	{/if}
</div>
