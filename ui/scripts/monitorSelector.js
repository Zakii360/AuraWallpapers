const MonitorSelector = (() => {
  const list = document.getElementById("monitor-list");

  async function load() {
    const [monitors, wallpapers, active] = await Promise.all([
      Api.monitors.list(),
      Api.wallpapers.list(),
      Api.wallpapers.active(),
    ]);
    render(monitors, wallpapers, active);
  }

  function render(monitors, wallpapers, active) {
    list.replaceChildren();
    if (!monitors.length) {
      const empty = document.createElement("div");
      empty.className = "effects-empty";
      empty.textContent = "Aura did not find any connected displays.";
      list.appendChild(empty);
      return;
    }

    for (const monitor of monitors) {
      const assignment = active.find((item) => item.monitorId === monitor.id);
      const card = document.createElement("div");
      card.className = "monitor-card";
      const info = document.createElement("div");
      info.className = "monitor-info";
      const glyph = document.createElement("span");
      glyph.className = "monitor-glyph";
      const copy = document.createElement("div");
      const name = document.createElement("div");
      name.className = "monitor-name";
      name.textContent = monitor.name;
      if (monitor.isPrimary) {
        const badge = document.createElement("span");
        badge.className = "monitor-badge";
        badge.textContent = "Primary";
        name.appendChild(badge);
      }
      const resolution = document.createElement("div");
      resolution.className = "monitor-resolution";
      resolution.textContent = `${monitor.width} × ${monitor.height} · ${monitor.x}, ${monitor.y}`;
      copy.append(name, resolution);
      info.append(glyph, copy);

      const select = document.createElement("select");
      select.setAttribute("aria-label", `Wallpaper for ${monitor.name}`);
      const none = document.createElement("option");
      none.value = "";
      none.textContent = "No wallpaper";
      select.appendChild(none);
      for (const wallpaper of wallpapers) {
        const option = document.createElement("option");
        option.value = wallpaper.id;
        option.textContent = wallpaper.name;
        select.appendChild(option);
      }
      select.value = assignment?.wallpaperId || "";
      select.addEventListener("change", async () => {
        try {
          if (select.value) await Api.wallpapers.apply(select.value, monitor.id);
          else await Api.wallpapers.stop(monitor.id);
          AppNotice.show(select.value ? "Display wallpaper updated" : "Wallpaper cleared from display");
        } catch (error) { AppNotice.show(error.message, true); }
      });
      card.append(info, select);
      list.appendChild(card);
    }
  }

  return { load };
})();
