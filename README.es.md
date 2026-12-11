<p align="center"><img src="assets/logo.svg" width="112" alt="Stacklog logo"></p>

<h1 align="center">Stacklog</h1>

[English](README.md) | [Русский](README.ru.md) | Español | [Deutsch](README.de.md) | [Français](README.fr.md)

Catálogo de escritorio de una colección personal de soportes físicos: CD (música), DVD/Blu-ray (películas) y libros.
Lleva el control de lo que ya tienes y de una lista de deseos, con precios, enlaces a tiendas y portadas.

Estado: desarrollo temprano.

Los elementos se pueden rellenar en línea: la música desde MusicBrainz (por código de barras o título) con la portada del Cover Art Archive, las películas y series desde TMDB (necesita tu propia clave API gratuita) y los libros desde Open Library (por ISBN o título, sin clave). La entrada manual siempre funciona.

La lista admite búsqueda y ordenación, y el botón «Gastos» muestra cuánto dinero se ha gastado por categoría (por moneda, sin conversión).

Atajos: Ctrl+N añade un elemento, Ctrl+F salta a la búsqueda y Esc cierra una ventana. La lista puede verse amplia o compacta, y las opciones de vista se recuerdan.

El menú «Copia de seguridad» exporta toda la biblioteca (con las portadas) a un único archivo ZIP y la importa de nuevo. La importación solo añade elementos y omite los que ya están en la biblioteca.

La interfaz está disponible en inglés, ruso, español, alemán y francés. Elige el idioma en el desplegable de la esquina superior derecha; la elección se recuerda. En el primer arranque la aplicación usa el idioma elegido en el instalador o, si no hay ninguno (por ejemplo, con el exe portátil), inglés. Los textos están en `src/i18n.rs`. El aviso de atribución de TMDB que aparece más abajo se mantiene en inglés a propósito.

Hecha con Rust y egui. Los datos se guardan en local con SQLite, por defecto junto al ejecutable (portátil). Un instalador puede indicar a la aplicación otra carpeta de datos, la moneda predeterminada y el idioma mediante un archivo `install.ini` situado junto al ejecutable.

## Compilación

    cargo run --release

Los `.exe` para Windows los genera GitHub Actions. Cada compilación correcta de `main` se publica en la página de Releases como «Stacklog v<versión>» con dos archivos: el instalador (`...-setup.exe`) y el exe portátil. La versión se toma de `Cargo.toml` (x.y.z, opcionalmente con un sufijo como `-1`). Sube `version` allí para obtener un nuevo release; si se vuelve a subir la misma versión, se reemplaza el exe de ese release.

## Instalador

`installer/stacklog.iss` es un script de Inno Setup 6. Instala solo para el usuario actual (sin permisos de administrador) y pregunta el idioma (inglés, ruso, español, alemán o francés), la carpeta de datos y la moneda predeterminada, que escribe en `install.ini`. Al desinstalar nunca se borra la carpeta de datos.

    cargo build --release
    iscc /DAppVersion=0.1.9 /DAppNumVersion=0.1.9 installer\stacklog.iss

El instalador se genera en `dist\`.

## Licencia

[PolyForm Noncommercial License 1.0.0](LICENSE). Gratuita para uso personal y otros usos no comerciales; el uso comercial requiere un permiso aparte del autor. Es una licencia de código disponible (source-available), no de código abierto.

## Créditos

This product uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB.

Los datos y las portadas de los libros proceden de [Open Library](https://openlibrary.org).
