<p align="center"><img src="assets/logo.svg" width="112" alt="Logotipo de Stacklog"></p>

<h1 align="center">Stacklog</h1>

<p align="center">Un catálogo rápido de tu colección física que funciona sin conexión: CD, DVD / Blu-ray y libros.</p>

<p align="center"><a href="README.md">English</a> | <a href="README.ru.md">Русский</a> | Español | <a href="README.de.md">Deutsch</a> | <a href="README.fr.md">Français</a></p>

<p align="center"><a href="../../releases/latest"><b>Descargar la última versión</b></a></p>

---

Stacklog lleva la cuenta de lo que ya tienes en la estantería y de lo que aún quieres comprar, con precios, enlaces a tiendas y portadas grandes. Todo se queda en tu ordenador: sin cuenta, sin nube, sin anuncios.

<p align="center"><img src="assets/screenshots/list.png" alt="Lista de libros con portadas grandes, precios y estado"></p>
<p align="center"><img src="assets/screenshots/grid-spent.png" width="49%" alt="Vista de cuadrícula con la ventana de gastos"> <img src="assets/screenshots/edit.png" width="49%" alt="Formulario de edición con búsqueda en Open Library"></p>

## Funciones

**Colección**
- Tres secciones que funcionan igual: **CD** (música), **DVD / Blu-ray / 4K UHD** (películas y series) y **libros** (tapa dura, tapa blanda).
- Cada elemento está en **Tengo** o en **Deseados**, con precio, moneda, enlace a la tienda, código de barras o ISBN, año, sello / estudio / editorial y notas.
- Portadas desde un archivo o una URL (PNG, JPEG), guardadas localmente para verlas sin conexión.

**Búsqueda automática**
- Música de **MusicBrainz** por código de barras o título, con la portada del **Cover Art Archive**.
- Películas y series de **TMDB** por título (necesitas tu propia clave API gratuita).
- Libros de **Open Library** por ISBN o por título y autor (sin clave).
- Eliges la edición correcta entre los resultados con un clic. La entrada manual siempre funciona.

**Navegación**
- **Lista** con portadas grandes o **cuadrícula** de portadas, en modo **amplio** o **compacto**.
- Búsqueda por título, artista / director / autor, sello, código de barras / ISBN y notas.
- Orden por fecha de alta, título, precio o año. Filtro: Todos / Tengo / Deseados.

**Dinero**
- La ventana **«Gastos»** muestra cuánto se ha ido en cada sección y en toda la colección, además del coste total de la lista de deseados.
- Varias monedas a la vez, sin mezclarlas ni convertirlas. Los elementos sin precio se cuentan aparte, para que los totales no parezcan más exactos de lo que son.

**Copia de seguridad**
- Exporta toda la biblioteca con portadas a un solo archivo ZIP e impórtala en cualquier ordenador.
- La importación solo añade elementos y omite los que ya tienes, así que repetirla no hace daño.

**Aspecto**
- Tema negro puro OLED con colores de acento suaves para cada sección.
- Cinco idiomas: English, Русский, Español, Deutsch, Français.
- Recuerda la pestaña, el filtro, la vista, la densidad, el orden y el idioma.

## Instalación

En la página [Releases](../../releases/latest) hay dos archivos para Windows (x64):

| Archivo | Qué es |
|---|---|
| `stacklog-v<versión>-windows-x64-setup.exe` | Instalador. No necesita permisos de administrador. Pregunta el idioma, la carpeta de datos (por defecto `Documentos\Stacklog`) y la moneda por defecto. Al desinstalar, tus datos no se borran. |
| `stacklog-v<versión>-windows-x64.exe` | Versión portable. Ponla en cualquier carpeta: la biblioteca se guarda justo a su lado. |

Los archivos no están firmados digitalmente, así que Windows SmartScreen puede avisar de un editor desconocido en el primer arranque.

### Clave de TMDB (solo películas)

La búsqueda de películas usa TMDB, que exige una clave API personal. Crea una cuenta gratuita en [themoviedb.org](https://www.themoviedb.org), solicita una clave API en los ajustes de la cuenta y pégala en Stacklog: abre el formulario de añadir en la pestaña DVD / BLU-RAY y pulsa **Clave API**. La clave se guarda solo en tu carpeta de datos (`settings.json`) y solo sale del ordenador en las peticiones a TMDB.

## Atajos

| Teclas | Acción |
|---|---|
| Ctrl+N | Añadir un elemento |
| Ctrl+F | Ir a la búsqueda |
| Esc o un clic fuera de la ventana | Cerrar la ventana abierta (sin guardar) |

## Tus datos

En la carpeta de datos están la biblioteca (`stacklog.db`, SQLite), la carpeta `covers` y `settings.json`. En la versión portable es la carpeta del exe; en la instalada, la carpeta elegida en el instalador. Para pasar a otro ordenador, usa **Copia de seguridad → Exportar** e **Importar**, o copia sin más la carpeta de datos.

## Compilar desde el código fuente

    cargo run --release

Las compilaciones para Windows salen de GitHub Actions: cada compilación correcta de `main` se publica como versión «Stacklog v<versión>», con la versión tomada de `Cargo.toml` (`x.y.z`, opcionalmente con un sufijo como `-1`). Volver a subir la misma versión reemplaza los archivos de esa publicación.

El instalador es un script de Inno Setup 6:

    cargo build --release
    iscc /DAppVersion=0.1.9 /DAppNumVersion=0.1.9 installer\stacklog.iss

El instalador se genera en `dist\`. Los textos de la interfaz están en `src/i18n.rs`.

Hecho con Rust, [egui](https://github.com/emilk/egui) y SQLite.

## Licencia

[PolyForm Noncommercial License 1.0.0](LICENSE.md). Gratis para uso personal y otros usos no comerciales; el uso comercial requiere un permiso aparte del autor. Es una licencia de código disponible (source-available), no de código abierto.

## Créditos

This product uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB.

Datos musicales de [MusicBrainz](https://musicbrainz.org), portadas del [Cover Art Archive](https://coverartarchive.org). Los datos y portadas de libros proceden de [Open Library](https://openlibrary.org).
