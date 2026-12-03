const Gallery = (() => {
  let wallpapers = [];
  let favorites = [];
  let activeAssignments = [];
  let primaryMonitorId = null;

  const grid = document.getElementById("gallery-grid");
  const searchInput = document.getElementById("gallery-search");
  const refreshButton = document.getElementById("gallery-refresh");
  const applyAllButton = document.getElementById("apply-all");
  const countLabel = document.getElementById("wallpaper-count");
  const emptyState = document.getElementById("gallery-empty");

  async function load() {
    const [list, settings, active, monitors] = await Promise.all([
      Api.wallpapers.list(),
      Api.settings.get(),
      Api.wallpapers.active(),
      Api.monitors.list(),
    ]);

    wallpapers = list;
    favorites = settings.favorites || [];
    activeAssignments = active;
    const primary = monitors.find((monitor) => monitor.isPrimary) || monitors[0];
    primaryMonitorId = primary ? primary.id : null;

    countLabel.textContent = `${wallpapers.length} scenes in your library`;
    render(currentFilter());

    const current = activeAssignments.find((item) => item.monitorId === primaryMonitorId);
    if (current) EffectsEditor.selectWallpaper(current.wallpaperId, primaryMonitorId);
  }

  function render(items) {
    grid.replaceChildren();
    emptyState.hidden = items.length > 0;
    countLabel.textContent = `${items.length} ${items.length === 1 ? "scene" : "scenes"}`;

    for (const wallpaper of items) {
      const applied = activeAssignments.some((item) => item.monitorId === primaryMonitorId && item.wallpaperId === wallpaper.id);
      const card = document.createElement("article");
      card.className = `wallpaper-card${applied ? " applied" : ""}`;

      const previewWrap = document.createElement("div");
      previewWrap.className = "preview-wrap";
      const preview = document.createElement("img");
      preview.className = "wallpaper-preview";
      preview.src = wallpaper.previewUrl;
      preview.alt = wallpaper.name;
      preview.loading = "lazy";
      previewWrap.appendChild(preview);

      if (applied) {
        const status = document.createElement("span");
        status.className = "wallpaper-status";
        status.textContent = "On this display";
        previewWrap.appendChild(status);
      }

      const info = document.createElement("div");
      info.className = "wallpaper-info";
      const top = document.createElement("div");
      top.className = "wallpaper-topline";
      const titleGroup = document.createElement("div");
      const name = document.createElement("div");
      name.className = "wallpaper-name";
      name.textContent = wallpaper.name;
      const author = document.createElement("div");
      author.className = "wallpaper-author";
      author.textContent = `by ${wallpaper.author}`;
      titleGroup.append(name, author);

      const favorite = document.createElement("button");
      favorite.className = `favorite-toggle${favorites.includes(wallpaper.id) ? " active" : ""}`;
      favorite.type = "button";
      favorite.title = favorites.includes(wallpaper.id) ? "Remove from favorites" : "Add to favorites";
      favorite.setAttribute("aria-label", favorite.title);
      favorite.textContent = favorites.includes(wallpaper.id) ? "★" : "☆";
      favorite.addEventListener("click", async () => {
        try {
          favorites = await Api.settings.toggleFavorite(wallpaper.id);
          render(currentFilter());
        } catch (error) { AppNotice.show(error.message, true); }
      });
      top.append(titleGroup, favorite);

      const description = document.createElement("p");
      description.className = "wallpaper-description";
      description.textContent = wallpaper.description;
      const footer = document.createElement("div");
      footer.className = "wallpaper-footer";
      const category = document.createElement("span");
      category.className = "wallpaper-category";
      category.textContent = wallpaper.category;
      const actions = document.createElement("div");
      actions.className = "wallpaper-actions";

      const effectsButton = document.createElement("button");
      effectsButton.className = "button quiet";
      effectsButton.type = "button";
      effectsButton.textContent = "Tune";
      effectsButton.addEventListener("click", () => {
        EffectsEditor.selectWallpaper(wallpaper.id, primaryMonitorId);
        document.querySelector('[data-view="effects"]').click();
      });

      const applyButton = document.createElement("button");
      applyButton.className = `button ${applied ? "secondary" : "primary"}`;
      applyButton.type = "button";
      applyButton.textContent = applied ? "Applied" : "Apply";
      applyButton.disabled = applied || !primaryMonitorId;
      applyButton.addEventListener("click", () => applyWallpaper(wallpaper));
      actions.append(effectsButton, applyButton);
      footer.append(category, actions);
      info.append(top, description, footer);
      card.append(previewWrap, info);
      grid.appendChild(card);
    }
  }

  async function applyWallpaper(wallpaper) {
    if (!primaryMonitorId) {
      AppNotice.show("No display was found", true);
      return;
    }
    try {
      await Api.wallpapers.apply(wallpaper.id, primaryMonitorId);
      activeAssignments = activeAssignments.filter((item) => item.monitorId !== primaryMonitorId);
      activeAssignments.push({ monitorId: primaryMonitorId, wallpaperId: wallpaper.id });
      render(currentFilter());
      EffectsEditor.selectWallpaper(wallpaper.id, primaryMonitorId);
      AppNotice.show(`${wallpaper.name} applied`);
    } catch (error) { AppNotice.show(error.message, true); }
  }

  function currentFilter() {
    const query = searchInput.value.trim().toLowerCase();
    if (!query) return wallpapers;
    return wallpapers.filter((wallpaper) =>
      [wallpaper.name, wallpaper.author, wallpaper.category, wallpaper.description].some((value) => value.toLowerCase().includes(query)),
    );
  }

  searchInput.addEventListener("input", () => render(currentFilter()));
  refreshButton.addEventListener("click", async () => {
    try {
      wallpapers = await Api.wallpapers.refresh();
      render(currentFilter());
      AppNotice.show("Library refreshed");
    } catch (error) { AppNotice.show(error.message, true); }
  });
  applyAllButton.addEventListener("click", async () => {
    const active = activeAssignments.find((item) => item.monitorId === primaryMonitorId);
    const wallpaper = wallpapers.find((item) => item.id === active?.wallpaperId);
    if (!wallpaper) {
      AppNotice.show("Apply a wallpaper to this display first", true);
      return;
    }
    try {
      await Api.wallpapers.applyToAll(wallpaper.id);
      activeAssignments = await Api.wallpapers.active();
      render(currentFilter());
      AppNotice.show(`${wallpaper.name} applied to every display`);
    } catch (error) { AppNotice.show(error.message, true); }
  });

  return { load };
})();
