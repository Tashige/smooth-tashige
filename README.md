# Smooth, versión de Tashige

Una barra para Windows 11 que reemplaza la de siempre, con tus apps, música con letra, notificaciones y más.

Es una versión modificada por Tashige de [Smooth](https://github.com/fursonek/smooth), de fursonek y colaboradores. **No es la versión oficial.** El texto original del proyecto está en [docs/ORIGINAL.md](docs/ORIGINAL.md) y puede describir funciones que aquí cambiaron.

## Descargar

Baja `Smooth-Tashige.zip` de la [última versión](https://github.com/Tashige/smooth-tashige/releases/latest), descomprime toda la carpeta y lee `LEEME.txt`.

Windows puede avisar que no conoce el programa, porque no está firmado. Si Defender dice que es un virus, no lo abras y avísanos en [Issues](https://github.com/Tashige/smooth-tashige/issues).

## Qué cambia

- Letra sincronizada de Spotify y Spotifast en la barra.
- Opción para ver los mensajes de WhatsApp con el nombre de quien escribe.
- La batería del control solo aparece si está conectado.
- Volumen en la tarjeta de música, conectado a Spotifast, y con el color de la portada.
- Las apps siguen en la barra al abrir el menú con la tecla Windows.
- La música se puede mover en pantalla completa y deja pasar los clics.
- Actualizaciones desde este repositorio.

## Actualizaciones

Smooth le pregunta a GitHub unas veces al día si hay una versión nueva y te avisa. No instala nada hasta que tú aceptas. Antes de cambiar el programa comprueba que el archivo sea el publicado, y si la versión nueva no arranca, regresa a la anterior. Se apaga en **Settings > About**.

## Qué sale a internet

- **GitHub:** la pregunta por versiones nuevas y su descarga. Si pones tu usuario de GitHub en los ajustes, también tu actividad pública, una vez por hora y sin iniciar sesión.
- **Better Lyrics y LRCLIB:** título, artista, álbum y duración de la canción, para buscar la letra. Se apaga en **Settings > Home panel**.

## Compilar

Con Rust y las herramientas de Windows: `cargo build --release --locked -p smooth-shell`.

## Licencia

[GPL 3.0](LICENSE), igual que el proyecto original. No está relacionado con Microsoft.
