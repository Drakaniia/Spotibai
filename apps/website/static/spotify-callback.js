const query = new URLSearchParams(location.search);
history.replaceState(null, "", location.pathname);

const state = query.getAll("state");
const code = query.getAll("code");
const error = query.getAll("error");
if (state.length === 1 && /^[A-Za-z0-9_-]{43}$/.test(state[0])) {
  const granted = code.length === 1 && code[0].length > 0 && error.length === 0;
  const denied = code.length === 0 && error.length === 1 && error[0].length > 0;
  if (granted || denied) {
    const result = new URLSearchParams({ state: state[0] });
    result.set(granted ? "code" : "error", granted ? code[0] : "access_denied");
    const link = document.getElementById("return");
    link.href = `com.spotibai.ytm://spotify/callback?${result}`;
    link.hidden = false;
    document.getElementById("message").textContent =
      "Open Spotibai to finish Spotify sign-in.";
  }
}
