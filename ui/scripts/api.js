const Api = (() => {
  async function request(path, options = {}) {
    const response = await fetch(path, {
      ...options,
      headers: { "Content-Type": "application/json", ...(options.headers || {}) },
    });
    const result = await response.json();
    if (!response.ok || !result.ok) {
      throw new Error(result.error || `Request failed (${response.status})`);
    }
    return result.data;
  }

  const post = (path, body) => request(path, { method: "POST", body: JSON.stringify(body) });

  return {
    wallpapers: {
      list: () => request("/api/wallpapers"),
      refresh: () => request("/api/wallpapers"),
      apply: (wallpaperId, monitorId) => post("/api/apply", { wallpaperId, monitorId }),
      applyToAll: (wallpaperId) => post("/api/apply-all", { wallpaperId }),
      stop: (monitorId) => post("/api/stop", { monitorId }),
      active: () => request("/api/wallpapers/active"),
    },
    effects: {
      definitions: () => request("/api/effects/definitions"),
      get: (wallpaperId) => request(`/api/effects?wallpaperId=${encodeURIComponent(wallpaperId)}`),
      set: (monitorId, wallpaperId, effects) => post("/api/effects", { monitorId, wallpaperId, effects }),
    },
    settings: {
      get: () => request("/api/settings"),
      update: (partial) => post("/api/settings", partial),
      toggleFavorite: (wallpaperId) => post("/api/favorite", { wallpaperId }),
    },
    monitors: {
      list: () => request("/api/monitors"),
    },
  };
})();
