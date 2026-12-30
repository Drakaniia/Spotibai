<script lang="ts">
	import { redirectOptions } from '$lib/ipc/spotifyCatalog';
    import { page } from '$app/state';
    import { onMount } from 'svelte';
	import { invoke, isTauri } from '@tauri-apps/api/core';
	import { listen } from '@tauri-apps/api/event';
	import { AudioLines, Search, Heart, ListMusic, Disc3, History, Radio, Timer, Play, Plus, X, Bookmark, ChevronRight, Laptop, CircleUserRound, Headphones } from '@lucide/svelte';
	import { items, normalize, parseLink, togglePin, uri, type Account, type Device, type Item, type ResponseData } from './media';
	import './player.css';

	const tabs = [
		['pins','Favorites',Bookmark], ['playlists','Playlists',ListMusic], ['liked','Liked songs',Heart],
		['albums','Albums',Disc3], ['recent','Recent',History], ['queue','Queue',AudioLines], ['devices','Devices',Laptop]
	] as const;
	const native = isTauri();
	let account = $state<Account>();
	let profile = $derived(account?.profile);
	let view = $state('pins');
	let title = $state('Favorites');
	let query = $state('');
	let rows = $state<Item[]>([]);
	let pins = $state<Item[]>([]);
	let collection = $state<Item>();
	let selected = $state<Item>();
	let devices = $state<Device[]>([]);
	let device = $state('');
	let message = $state('');
	let busy = $state(false);
	let offset = $state(0);
	let playlistName = $state('');
	let adding = $state<Item>();
	let choices = $state<Item[]>([]);
	let deadline = $state(0);
	let now = $state(Date.now());
	let session = $state<Item[]>([]);
	let generation = 0;
	let lastRequest: Record<string,string> = {};
	let visible = $derived(view === 'pins' ? pins : view === 'session' ? session : rows);
	let pinKey = $derived('spotibai:pins:' + (profile?.id || 'guest'));

	function accountChanged(next: Account) {
		const changed = profile?.id !== next.profile?.id;
		account = next;
		message = next.error ?? '';
		if (changed) {
			generation++;
			if (!next.profile) selected = undefined; collection = adding = undefined;
			device = '';
			devices = []; session = []; choices = []; rows = [];
			deadline = offset = 0; busy = false; query = playlistName = '';
			view = 'pins'; title = 'Favorites';
			readPins();
			if (next.profile) void browse('playlists', 'Playlists');
		}
	}
	function readPins() {
		try { pins = JSON.parse(localStorage.getItem(pinKey) || '[]'); }
		catch { pins = []; }
	}
	function pin(item: Item) {
		pins = togglePin(pins,item);
		try { localStorage.setItem(pinKey, JSON.stringify(pins)); }
		catch { message = 'Favorites are only available for this session.'; }
	}
	async function auth(action: string) {
		try { accountChanged(await invoke<Account>('spotify_' + action, action==='connect'?redirectOptions():{})); }
		catch (error) { message = String(error); }
	}
	onMount(() => {
        const linked = parseLink(page.url.searchParams.get('uri') || '');
        if (linked) void play(linked);
		readPins();
		const listener = native ? listen<Account>('spotify://account-changed', e => accountChanged(e.payload)) : undefined;
		if (listener) void listener.then(() => auth('account')).catch(e => message = String(e));
		const tick = setInterval(() => {
			now = Date.now();
			if (deadline && now >= deadline) {
				deadline = 0;
				if (device) void command('pause');
				else selected = undefined;
				message = 'Sleep timer ended.';
			}
		}, 1000);
		const sync = setInterval(() => {
			if (profile && view === 'queue' && !busy && !document.hidden && !message) void load(false, true);
		}, 15000);
		return () => { clearInterval(tick); clearInterval(sync); void listener?.then(stop => stop()); };
	});

	async function api(request: Record<string,unknown>, start = 0) {
		return (await invoke<ResponseData | null>('spotify_request', { request, offset: start })) ?? {};
	}
	async function browse(action: string, label: string, item?: Item) {
		generation++; busy = false; rows = []; offset = 0; message = ''; adding = undefined;
		view = action; title = label; collection = item; playlistName = '';
		if (action === 'pins' || action === 'session') return;
		if (!profile) { message = 'Sign in to access your Spotify library and devices.'; return; }
		lastRequest = { action };
		if (item) lastRequest.id = item.id;
		if (action === 'search') lastRequest.query = query.trim();
		await load();
	}
	async function load(more = false, silent = false) {
		const current = ++generation;
		const start = more ? offset : 0;
		if (!silent) busy = true;
		try {
			const data = await api(lastRequest, start);
			if (generation !== current) return;
			if (view === 'devices') devices = data.devices || [];
			if (view === 'queue' && device) selected = normalize(data.currently_playing);
			rows = [...(more ? rows : []), ...items(data)];
			offset = data.next ? start + (data.limit || 30) : 0;
		} catch (error) { if (generation === current) message = String(error); }
		finally { if (generation === current) busy = false; }
	}
	function search() {
		const item = parseLink(query);
		if (item) void play(item);
		else if (query.trim()) void browse('search','Search results');
	}
	async function play(item: Item) {
		message = '';
		if (device) {
			try { await api({action:'play',device,uri:uri(item)}); }
			catch(error) { message = String(error); return; }
		}
		selected = item;
		session = [item, ...session].slice(0,100);
	}
	async function command(action: string, fields: Record<string,unknown> = {}, success = '') {
		message = '';
		try {
			await api({action,device,...fields});
			message = success;
			return true;
		} catch (error) { message = String(error); return false; }
	}
	async function transfer(target: Device) {
		if (await command('transfer',{device:target.id})) {
			selected = undefined; deadline = 0; device = target.id;
			void browse('queue','Queue');
		}
	}
	async function editPlaylist() {
		const name = playlistName.trim();
		if (!name) return;
		if (await command(collection ? 'rename' : 'create', {id:collection?.id,name})) void browse('playlists','Playlists');
	}
	async function choose(item: Item) {
		try {
			const data = await api({action:'playlists'});
			choices = items(data).filter(p => p.owner === profile?.id);
			adding = item;
		} catch(error) { message = String(error); }
	}
</script>

<div class="shell">
	<header>
		<div class="brand"><AudioLines size={25}/>Spotibai</div>
		<form class="search" onsubmit={e => {e.preventDefault(); search();}}>
			<Search size={18}/><input aria-label="Search Spotify or paste a Spotify link" placeholder={profile ? 'Search music or paste a Spotify link' : 'Paste a Spotify link'} bind:value={query}/>
			<button aria-label="Search"><ChevronRight size={19}/></button>
		</form>
		{#if profile}
			<button class="account" onclick={() => auth('disconnect')} title="Sign out"><CircleUserRound size={18}/>{profile.display_name || 'Spotify'} · Sign out</button>
		{:else if native}
			<button class="primary" disabled={!account?.configured} onclick={() => auth(account?.connecting ? 'cancel' : 'connect')}>{account?.connecting ? 'Cancel sign-in' : 'Sign in with Spotify'}</button>
		{/if}
	</header>
	<nav>
		<small>COLLECTION</small>
		{#each tabs as [id,label,Icon]}
			<button class:active={view===id} onclick={() => browse(id,label)}><Icon size={18}/>{label}</button>
		{/each}
		<button class:active={view==='session'} onclick={() => browse('session','This session')}><Headphones size={18}/>This session</button>
	</nav>
	<main>
		{#if !profile}
			<section class="welcome">
				<Radio size={36}/><h1>Your music, in Spotibai.</h1>
				<p>Paste a Spotify track, album or playlist link above to listen here.</p>
				<p>{!native ? 'Open the installed app to sign in.' : account?.configured === false ? 'This build needs a Spotify client ID for sign-in.' : 'Sign in to browse your library and edit playlists.'}</p>
			</section>
		{/if}
		{#if message}<div class="notice" role="status">{message}<button aria-label="Dismiss" onclick={() => message=''}><X size={16}/></button></div>{/if}
		{#if adding}
			<div class="notice"><strong>Add {adding.name} to</strong><button onclick={() => adding=undefined}>Cancel</button></div>
			{#each choices as list}
				<button class="choice" onclick={async () => {if (await command('add',{id:list.id,track:adding?.id},'Added to '+list.name)) adding=undefined;}}>{list.name}</button>
			{:else}<p>Create a private playlist first.</p>{/each}
		{:else}
			<div class="heading"><h2>{title}</h2>
				{#if collection}<button class="primary" onclick={() => play(collection!)}><Play size={15}/>Play collection</button>{/if}
				{#if view === 'queue' && profile}<button onclick={() => browse('queue','Queue')}>Refresh</button>{/if}
			</div>
			{#if profile && (view==='playlists' || (view==='playlist' && collection?.owner===profile.id))}
				<form class="edit" onsubmit={e=>{e.preventDefault(); void editPlaylist();}}>
					<input aria-label="Playlist name" placeholder={collection ? 'New name' : 'Private playlist name'} maxlength="100" bind:value={playlistName}/>
					<button disabled={!playlistName.trim()}>{collection ? 'Rename' : 'Create playlist'}</button>
				</form>
			{/if}
			{#if view === 'devices'}
				<button class="choice" class:active={!device} onclick={() => {device='';selected=undefined;deadline=0;}}>Inside Spotibai</button>
				<p>Spotify Connect transfers require Premium. Switching back leaves remote playback on that device.</p>
				{#each devices as d}<button class="choice" disabled={!d.id || d.is_restricted || profile?.product==='open' || profile?.product==='free'} onclick={() => transfer(d)}>{d.name}{d.is_active ? ' · Active' : ''}</button>
				{:else}{#if !busy}<p>No available devices.</p>{/if}{/each}
			{:else}
				{#if view==='queue'}<p>Spotify Connect queue · Refreshes every 15 seconds. Embedded playback has its own queue.</p>{/if}
				{#if view==='session'}<p>Music opened during this session.</p>{/if}
				{#each visible as item}
					{@const list = item.type==='playlist' || item.type==='album'}
					{@const pinned = pins.some(p=>uri(p)===uri(item))}
					<article class:current={selected && uri(selected)===uri(item)}>
						<button class="row" onclick={() => list && profile ? browse(item.type,item.name,item) : play(item)}>
							{#if item.image}<img src={item.image} alt="" loading="lazy"/>{:else}<Disc3 size={32}/>{/if}
							<span><strong>{item.name}</strong><em>{item.detail}</em></span>
						</button>
						<button aria-label={'Play '+item.name} onclick={() => play(item)}><Play size={17}/></button>
						<button class:lit={pinned} aria-label="Favorite" aria-pressed={pinned} onclick={() => pin(item)}><Bookmark size={17} fill={pinned?'currentColor':'none'}/></button>
						{#if profile && item.type==='track'}
							<button title="Add to playlist" aria-label="Add to playlist" onclick={() => choose(item)}><Plus size={18}/></button>
							<button title={view==='liked'?'Unlike':'Like'} aria-label={view==='liked'?'Unlike':'Like'} onclick={async()=>{if(await command('save',{track:item.id,saved:view!=='liked'},view==='liked'?'Removed from Liked songs':'Saved to Liked songs') && view==='liked') await load();}}><Heart size={17} fill={view==='liked'?'currentColor':'none'}/></button>
							{#if device}<button onclick={() => command('enqueue',{track:item.id},'Queued')}>Queue</button>{/if}
							{#if view==='playlist' && collection?.owner===profile.id}<button aria-label="Remove from playlist" onclick={async()=>{if(await command('remove',{id:collection?.id,track:item.id})) await load();}}><X size={16}/></button>{/if}
						{/if}
					</article>
				{:else}
					{#if !busy && !message}<p>{view==='pins' ? 'Bookmark music to keep it here on this device.' : 'Nothing here yet.'}</p>{/if}
				{/each}
				{#if offset}<button disabled={busy} onclick={()=>load(true)}>Load more</button>{/if}
			{/if}
			{#if busy}<p role="status">Loading Spotify…</p>{/if}
		{/if}
	</main>
	<aside>
		<div class="heading"><small>{device ? 'SPOTIFY CONNECT' : 'IN SPOTIBAI'}</small>
			{#if selected && !device}<button aria-label="Close player" onclick={() => {selected=undefined;deadline=0;}}><X size={17}/></button>{/if}
		</div>
		{#if device}
			<strong>{devices.find(d=>d.id===device)?.name}</strong>
			<div class="controls">{#each ['previous','resume','pause','next'] as action}<button onclick={()=>command(action)}>{action}</button>{/each}</div>
		{:else if selected}
			{#key uri(selected)}
				<iframe title="Spotify player" src={'https://open.spotify.com/embed/'+selected.type+'/'+selected.id+'?theme=0'} allow="autoplay; clipboard-write; encrypted-media; fullscreen; picture-in-picture"></iframe>
			{/key}
		{:else}
			<div class="idle"><AudioLines size={64}/><strong>Choose something to play</strong></div>
		{/if}
		{#if selected}
			<button class="choice" onclick={()=>pin(selected!)}><Bookmark size={16}/>{pins.some(p=>uri(p)===uri(selected!))?'Remove favorite':'Favorite'} · {selected.name}</button>
		{/if}
		{#if selected || device}
			<div class="timer"><Timer size={17}/>Sleep timer
				{#if deadline}<button onclick={()=>deadline=0}>{Math.ceil((deadline-now)/60000)} min · Cancel</button>
				{:else}{#each [15,30,60] as min}<button onclick={()=>deadline=Date.now()+min*60000}>{min}m</button>{/each}{/if}
			</div>
		{/if}
		<p>Spotify controls playback. Free accounts may hear ads or previews. Keep Spotibai open for the timer.</p>
	</aside>
</div>

