(async () => {
  const ipc = window.__TAURI_INTERNALS__;
  const waitFor = async (label, check) => {
    for (let i = 0; i < 200; i++) {
      const result = check();
      if (result) return result;
      await new Promise(resolve => setTimeout(resolve, 50));
    }
    throw new Error("Timed out waiting for " + label);
  };
  const button = text => [...document.querySelectorAll("button")]
    .find(el => !el.disabled && el.textContent.trim().startsWith(text));
  try {
    await waitFor("connection view", () => document.querySelector("#manual-host"));
    await ipc.invoke("get_active_device");
    if (document.querySelector("#manual-port") || button("Pair with code")) {
      throw new Error("Advanced controls visible by default");
    }
    await waitFor("saved TV approval", () => document.querySelector("#unauthorized-modal-title"));
    button("Cancel").click();
    await waitFor("approval to close", () => !document.querySelector("#unauthorized-modal-title"));
    const host = document.querySelector("#manual-host");
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(host, "192.0.2.9");
    host.dispatchEvent(new Event("input", { bubbles: true }));
    host.form.querySelector('button[type="submit"]').click();
    await waitFor("manual TV approval", () => document.querySelector("#unauthorized-modal-title"));
    button("Cancel").click();
    await waitFor("approval to close", () => !document.querySelector("#unauthorized-modal-title"));
    button("Advanced").click();
    (await waitFor("pair button", () => button("Pair with code"))).click();
    await waitFor("pairing form", () =>
      document.querySelector("#pair-port") && document.querySelector("#pair-connect-port"));
    (await waitFor("cancel button", () => button("Cancel"))).click();
    await waitFor("dialog to close", () => !document.querySelector("#pair-port"));
    const devices = await ipc.invoke("list_saved_devices");
    if (!Array.isArray(devices)) throw new Error("Unexpected saved devices response");
    await ipc.invoke("smoke_pass");
  } catch (error) {
    await ipc.invoke("smoke_fail", { message: String(error) });
  }
})();
