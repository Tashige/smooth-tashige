# Smooth 0.7.15 · Pilune Tashige

Esta versión modificada del 29 de diciembre de 2026 ofrece el cambio opcional a una variante de [Pilune](https://github.com/JunnDung/pilune/tree/b045d999b1d016ce87dbbd379dfd6a91bfe8a11b). Ambos proyectos mantienen sus licencias GPLv3. No es una versión oficial.

## Cambio de barra
Abre SmoothOffline.exe normalmente y espera unos 23 segundos. Elige Sí para cerrar Smooth e instalar Pilune en %LOCALAPPDATA%\Programs\Pilune-Tashige-715. Elige No para conservar Smooth. Para abrir la pregunta de nuevo usa `SmoothOffline.exe --pilune`. El modo de prueba no muestra el aviso. Las instalaciones existentes de Pilune y los inicios personalizados pueden impedir el cambio.

Si Smooth tenía inicio automático estándar, su acceso Smooth.lnk se guarda en la carpeta nueva y se crea Pilune-Tashige.lnk. Para volver, sal de Pilune, abre shell:startup con Win+R, retira ese acceso nuevo y devuelve el anterior a esa carpeta si se guardó. Abre el ejecutable original de Smooth. Se mantienen sus ajustes. Pilune usa su propia configuración.

## Funciones
- La isla usa reproductores musicales reconocidos, incluidos Spotify y Spotifast. Excluye navegadores y sesiones marcadas como vídeo. Los pódcasts que la app declara como música pueden aparecer.
- Letras con iluminación, isla flotante en pantalla completa, volumen, cambios de barra en monitores secundarios y avisos en el monitor del cursor. WhatsApp oculta el texto por defecto.
- En Calendar selecciona el día y escribe Gym 6:30 PM -10m en Reminder. Pulsa Enter. También admite 18:30 y de 0 a 1440 minutos de antelación. Omite -10m para avisar solo al empezar. Meeting chime controla el sonido de Windows. Mantén Pilune abierto y la PC despierta y desbloqueada.
- Se pausan las actualizaciones automáticas oficiales de esta variante. Las letras pueden consultar LRCLIB y Better Lyrics enviando datos de la canción (título, artista, álbum y duración). No se incluyen cuentas, credenciales ni el complemento privado de correo. Consulta PRIVACY.md para las demás funciones de Pilune.

## Compilación en Windows
Descomprime Pilune-Source.zip y desde su raíz ejecuta `cargo build --locked --release -p pilune` con Rust y las herramientas de Windows indicadas en su README. Copia target/release/pilune.exe en la raíz del código de Smooth v0.7.15. Allí ejecuta `cargo build --locked --release -p smooth-shell --features pilune`. Distribuye target/release/smooth.exe como SmoothOffline.exe. Sin la función pilune se compila Smooth solo.
