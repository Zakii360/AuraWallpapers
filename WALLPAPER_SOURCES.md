# Wallpaper sources and references

The four bundled wallpaper renderers in `wallpapers/` are original AuraWallpapers GLSL implementations. No third-party shader code or animation assets are bundled.

---

# Starter wallpaper photo sources

These are six good starting images for the AuraWallpapers library. The website's scene gallery uses the same photos as remote previews. Each source page identifies the photographer and marks the image as free to use under the Unsplash License.

For installed wallpapers, download the original photo and keep it inside the wallpaper package. Local files keep wallpapers working without an internet connection. Use a 16:9 export around 2560 × 1440 when available.

## Recommended images

| Suggested wallpaper | Photographer | Original photo page | Direct image URL |
| --- | --- | --- | --- |
| Alpine Lake | Sarmat Batagov | https://unsplash.com/photos/alpine-lake-reflecting-rocky-mountains-QmQjvq_miQI | https://images.unsplash.com/photo-1793945870628-b55ef575fa07?auto=format&fit=crop&fm=jpg&ixid=NHwxMjA3fDA%3D&ixlib=rb-4.1.0&q=60&w=3000 |
| Misty Forest | Zetong Li | https://unsplash.com/photos/mist-blankets-a-forest-of-tall-evergreen-trees-0ILbnYRoJY8 | https://images.unsplash.com/photo-1753938204221-fb37da50aefc?auto=format&fit=crop&fm=jpg&ixid=NHwxMjA3fDA%3D&ixlib=rb-4.1.0&q=60&w=3000 |
| Open Water | Curioso Photography | https://unsplash.com/photos/high-angle-photo-of-blue-water-MGbX2v0c3e4 | https://images.unsplash.com/photo-1555579791-055d87795ee6?auto=format&fit=crop&fm=jpg&ixid=NHwxMjA3fDA%3D&ixlib=rb-4.1.0&q=60&w=3000 |
| Desert Dunes | Alexander Psiuk | https://unsplash.com/photos/desert-dunes-stretch-toward-a-serene-clear-sky-cczug9CpFpU | https://images.unsplash.com/photo-1750859876274-7d8b7a4cb1e0?auto=format&fit=crop&fm=jpg&ixid=NHwxMjA3fDA%3D&ixlib=rb-4.1.0&q=60&w=3000 |
| City After Dark | Muhd Asyraaf | https://unsplash.com/photos/city-lights-under-black-clouds-ailU6f1R9N4 | https://images.unsplash.com/photo-1505273471770-de630b5d5c5d?auto=format&fit=crop&fm=jpg&ixid=NHwxMjA3fDA%3D&ixlib=rb-4.1.0&q=60&w=3000 |
| Clean Lines | Divyang Parmar | https://unsplash.com/photos/modern-building-corner-against-a-clear-blue-sky-Xb6QXeOuKdk | https://images.unsplash.com/photo-1767036751655-90273caa932c?auto=format&fit=crop&fm=jpg&ixid=NHwxMjA3fDA%3D&ixlib=rb-4.1.0&q=60&w=3000 |

## Add one to a wallpaper package

1. Open one of the original photo pages above and download the photo.
2. Put the downloaded image in the wallpaper's folder as `preview.jpg`.
3. Set the wallpaper manifest's `preview` value to `preview.jpg`.
4. Point the wallpaper HTML at the local image:

```html
<img id="background" src="preview.jpg" alt="">
```

The Unsplash License allows free use, including commercial use, without requiring attribution. Keeping the photographer's name and source link in your package is still appreciated. Review the current license before redistributing a modified photo or using imagery that contains recognizable people, logos, brands, or protected artwork:

- https://unsplash.com/license
- https://unsplash.com/terms
