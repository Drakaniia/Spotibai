import type { RoomView } from "$lib/ipc";
import { emit } from "../bus";

let room: RoomView | null = null;

function broadcast() {
  emit("together://state", room);
}

export const handlers = {
  together_get_state: () => room,
  together_create_room: ({
    name,
    askToJoin,
  }: {
    name: string;
    askToJoin?: boolean;
  }) => {
    const myName = name.trim() || "Listener";
    room = {
      code: "K7QXM2PA9DTE",
      hosting: true,
      myName,
      myId: "mock-host-id",
      phase: "live",
      relays: 3,
      members: [{ id: "mock-host-id", name: myName, host: true }],
      hostName: myName,
      open: false,
      chat: [
        {
          name: "",
          text: "Room open. Share the code so friends can join.",
          system: true,
          at: Date.now(),
        },
      ],
      track: null,
      hostPrivate: false,
      holding: false,
      endedReason: null,
      requests: [],
      askToJoin: askToJoin ?? true,
    };
    broadcast();
    return room;
  },
  together_join_room: ({ code, name }: { code: string; name: string }) => {
    const cleaned = code.toUpperCase().replace(/[^A-Z0-9]/g, "");
    if (cleaned.length !== 12) {
      throw new Error(
        "Invalid room code (expected 12 characters like K7QX-M2PA-9DTE)",
      );
    }
    const myName = name.trim() || "Listener";
    room = {
      code: cleaned,
      hosting: false,
      myName,
      myId: "mock-guest-id",
      phase: "live",
      relays: 2,
      members: [
        { id: "mock-host-id", name: "Host", host: true },
        { id: "mock-guest-id", name: myName },
      ],
      hostName: "Host",
      open: true,
      chat: [
        {
          name: "",
          text: "You joined Host's room",
          system: true,
          at: Date.now(),
        },
      ],
      track: null,
      hostPrivate: false,
      holding: false,
      endedReason: null,
      requests: [],
      askToJoin: false,
    };
    broadcast();
    return room;
  },
  together_leave_room: () => {
    room = null;
    broadcast();
  },
  together_approve: ({ id }: { id: string }) => {
    if (!room) return;
    const req = room.requests.find((r) => r.id === id);
    if (!req) return;
    room = {
      ...room,
      requests: room.requests.filter((r) => r.id !== id),
      members: [...room.members, req],
    };
    broadcast();
  },
  together_reject: ({ id }: { id: string }) => {
    if (!room) return;
    room = { ...room, requests: room.requests.filter((r) => r.id !== id) };
    broadcast();
  },
  together_remove_member: ({ id }: { id: string }) => {
    if (!room) return;
    room = { ...room, members: room.members.filter((m) => m.id !== id) };
    broadcast();
  },
  together_set_ask_to_join: ({ on }: { on: boolean }) => {
    if (!room) return;
    room = { ...room, askToJoin: on };
    broadcast();
  },
  together_set_open: ({ on }: { on: boolean }) => {
    if (!room) return;
    room = { ...room, open: on };
    broadcast();
  },
  together_send_chat: ({ text }: { text: string }) => {
    if (!room || !text.trim()) return;
    room = {
      ...room,
      chat: [
        ...room.chat,
        {
          name: room.myName,
          text: text.trim(),
          mine: true,
          system: false,
          at: Date.now(),
        },
      ],
    };
    broadcast();
  },
};
