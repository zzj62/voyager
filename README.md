<img src="docs/voyager.png" width="82" alt="Ojo rojo de voyager">

# voyager

Visor de imágenes, vídeos y documentos PDF para Windows x64, escrito en Rust. Incluye edición con historial de deshacer y rehacer, búsqueda en PDF y un reproductor con controles flotantes.

**[Descargar el instalador para Windows x64](https://github.com/zzj62/voyager/releases/latest/download/voyager-Setup-x64.exe)** · [Versión portátil](https://github.com/zzj62/voyager/releases/latest/download/voyager.zip) · [Versiones y sumas SHA-256](https://github.com/zzj62/voyager/releases)

[**Guía visual paso a paso**](docs/GUIA.md) · [Editar imágenes](docs/GUIA.md#2-dibujar-una-flecha-y-guardar-una-copia) · [Leer PDF](docs/GUIA.md#3-leer-dos-páginas-de-un-pdf) · [Reproducir vídeos](docs/GUIA.md#4-controlar-un-vídeo)

![voyager con una imagen abierta y los controles flotantes de zoom, marcado y navegación](docs/visor.png)

| Lectura a doble página | Reproducción de vídeo |
| --- | --- |
| [![Panel lateral y dos páginas de un PDF](docs/pdf.png)](docs/GUIA.md) | [![Reproductor con barra flotante](docs/video.png)](docs/GUIA.md) |

## Instalación en Windows

1. Cierra voyager si ya está abierto y ejecuta el instalador. Requiere Windows 10 versión 2004 o posterior para x64. La aplicación y el instalador no tienen firma digital.
2. Elige si quieres un acceso directo en el escritorio. El instalador añade voyager a Inicio y a «Abrir con» sin pedir permisos de administrador.
3. Para abrir siempre un formato con voyager, ve a **Configuración → Aplicaciones → Aplicaciones predeterminadas**. Windows mantiene tu elección para cada extensión.

Para desinstalar, usa **Configuración → Aplicaciones**. Las posiciones de lectura se conservan. Para usar la edición portátil, extrae el ZIP completo y abre voyager.exe.

## Vídeo

Arrastra un vídeo a voyager, pulsa Ctrl+O o elige voyager en «Abrir con». La barra flotante se oculta al reproducir y reaparece al mover el puntero. La barra permanece centrada en la parte inferior. Solo se pueden arrastrar los controles de volumen y de progreso. Los triángulos dobles recorren el vídeo sin audio a 2×, 5×, 10×, 30× o 60×. Pulsa el botón central o Espacio para volver a velocidad normal, pausar o continuar. Arrastra la barra de progreso o salta cinco segundos con ← y →. Ctrl+← y Ctrl+→ pasan al vídeo anterior o siguiente por nombre en la misma carpeta. Ajusta el volumen con la rueda o ↑ y ↓. M alterna el silencio y F11 alterna la pantalla completa.

**Volumen entre sesiones.** voyager recuerda el último nivel y el estado de silencio de tu usuario, incluso al cerrar la aplicación. La edición instalada y la portátil comparten el ajuste en %LOCALAPPDATA%/VoyagerVistaPrevia/volume.txt. Los dos [deslizadores de cristal](docs/GUIA.md#recordar-el-volumen) se amplían al pulsarlos y responden a la velocidad del arrastre.

El reproductor usa Windows MediaPlayer y Direct3D 11. Se registran MP4, M4V, MOV, MKV, AVI, WMV, WebM, MPG, MPEG, 3GP, 3G2, M2TS, MTS y ASF. La reproducción depende del contenedor y de los códecs de Windows. La presentación se limita a 1920 píxeles de lado mayor. Los archivos originales se mantienen intactos.

## Manejo

| Acción | Control |
|---|---|
| Abrir | Ctrl+O, arrastre de archivos o argumentos Unicode. Cada documento adicional se abre en una ventana |
| Navegar | Flechas. Pulsa el icono junto al semáforo para mostrar el panel. Arrastra su borde derecho para ajustar el ancho |
| Ajuste y tamaño real | Ctrl+0, Ctrl+1 o doble clic |
| Zoom y desplazamiento | + y −, rueda sobre imágenes, Ctrl+rueda sobre documentos y arrastre sobre el lienzo |
| PDF | Menú de tres puntos o clic derecho para elegir una página, dos páginas o desplazamiento continuo, y consultar el índice |
| Texto de PDF | Ctrl+F busca por página. Intro salta a la próxima coincidencia. Esc cierra la búsqueda. Ctrl+C copia el texto de la página |
| Región de texto | Mayús+arrastre y Ctrl+C para copiar texto de un rectángulo. En imágenes se usa OCR local. Para escaneos selecciona la región y elige «Reconocer y copiar texto» |
| Portapapeles | Ctrl+C sobre una imagen sin selección copia la imagen sobre blanco. El icono de hojas copia la ruta |
| Marcado | Pulsa el lápiz y después el nombre de la herramienta para elegir lápiz, línea, flecha, rectángulo, elipse, recorte, pixelado, subrayador, grosor o ajustes de color |
| Editar | Ctrl+R gira. La barra permite voltear, pasar a gris y elegir azul o rojo. Ctrl+Z y Ctrl+Y deshacen y rehacen |
| Exportar | Ctrl+S y Ctrl+Mayús+S exportan la imagen o página actual. Escribe .jpg para JPEG o .png para PNG |
| Imprimir | Ctrl+P invoca la acción de impresión de Windows para el original. Depende de la asociación instalada |
| Tema | En fotos y PDF, pulsa el círculo bicolor junto a los tres puntos o Ctrl+D. La elección se guarda para la próxima vez |
| Ventana | F11 expande al monitor, Esc sale del modo. Menú para cambiar el fondo de transparencia o la interpolación |

Los PDF protegidos solicitan la contraseña con entrada enmascarada. Se mantiene en memoria durante la sesión. La última página de cada PDF se guarda al cerrar o cambiar de documento en LocalAppData/VoyagerVistaPrevia/Reading con una huella de la ruta. Los documentos abiertos se notifican a Recientes de Windows. Las pruebas desactivan ambas funciones.

## Historial de edición

Puedes deshacer y rehacer sin un número máximo de pasos en la imagen o página actual. Exportar conserva el historial. Si deshaces y haces una edición nueva, se reemplaza la rama de rehacer. Cambiar de archivo o página o cerrar la ventana termina la sesión.

El visor conserva diferencias de píxeles en memoria hasta 32 MiB de datos. Para el resto utiliza un archivo temporal privado que Windows elimina al cerrar el archivo. El tamaño total depende de la memoria y del espacio libre en disco. Si falla el almacenamiento, el visor rechaza el cambio sin eliminar el historial anterior.

## Qué se guarda

Los cambios de marcado son temporales. Antes de abandonar un documento editado se pide confirmación. La exportación de imagen guarda el mapa de bits de trabajo completo, no solo el área visible. Se sincroniza un temporal del mismo directorio y se reemplaza el destino. Un fallo puede dejar el temporal. Se rechaza la ruta del original.

**Las imágenes grandes pueden perder resolución al editar o exportar.** El mapa base tiene como máximo 5600 píxeles de lado. Los mosaicos de alta resolución sirven para inspección. Las páginas PDF y los fotogramas de una animación se exportan como imágenes individuales. Para conservar un PDF usa las acciones específicas del menú, que extraen, omiten, mueven o combinan páginas del original. Arrastra una miniatura PDF sobre otra para guardar una copia con el nuevo orden. Las copias estructurales no conservan necesariamente firmas, formularios, marcadores o metadatos. No incluyen marcas rasterizadas.

## Componentes

- voyager.exe usa Win32, Direct2D, DirectWrite, WIC y WinRT. La ventana predeterminada usa una superficie BGRA premultiplicada, transparencia por píxel y esquinas de 19 DIP con cobertura fraccionaria. Al maximizar se omite la máscara. Las islas y el panel muestrean la imagen y aplican un desenfoque ponderado y desplazamiento radial por CPU. El motor alternativo VP_GPU=1 solicita selección automática de Direct2D y usa recorte binario. No garantiza GPU ni el mismo suavizado.
- pdfium.dll es PDFium 159.0.8149.0 de pypdfium2 5.15.2 para Windows x64. La carga es diferida, con verificación SHA-256. Se leen rangos del archivo bajo demanda. Sin la DLL correcta, o con VP_SYSTEM_PDF=1, Windows.Data.Pdf permite lectura básica. Las funciones avanzadas necesitan PDFium. No se habilita ejecución de JavaScript o acciones de vínculos. Las licencias acompañan al paquete.
- vista-codecs.exe es un auxiliar Rust para SVG, PSD, WebP y APNG. Se comunica por tubería binaria. El lector SVG omite recursos externos e imágenes incrustadas. Se limitan dimensiones, bytes y tiempo de espera del lector. El proceso auxiliar no es un entorno de seguridad aislado.
- JPEG, PNG y BMP se probaron con Windows. La ruta WIC rápida se usa si no se identifican marcas de orientación o perfil en la cabecera. WinRT solicita EXIF y conversión a sRGB para otros archivos. La detección no es exhaustiva. Los JPEG y BMP grandes de la ruta rápida admiten mosaicos de 1024 px, hasta 16 simultáneos. El coste real del acceso regional depende del códec.
- GIF animado usa composición en Rust. GIF y APNG se limitan a 300 cuadros y 80 MB de secuencia. APNG dentro de .png se detecta en los primeros 4 KiB. WebP se abre como imagen fija. SVG admite formas vectoriales y tiene limitaciones de texto y recursos. PSD admite la composición RGB de 8 bits sin compresión o con RLE.
- TIFF multipágina e ICO se delegan a Windows. HEIC/HEIF, AVIF y RAW dependen de los códecs instalados. JPEG XL carece de decodificador dedicado. OCR usa los idiomas disponibles en el perfil de Windows.
- La caché principal se ajusta entre 64 y 240 MB. Texturas, historial, decodificadores, animación y mosaicos tienen memoria adicional. Se descartan tareas antiguas entre etapas. Una llamada al códec ya iniciada puede continuar.

## Compilación y pruebas

Usa Rust estable MSVC x64, Visual Studio Build Tools, Windows SDK y Python 3.12 para pruebas y empaquetado. El repositorio incluye la DLL y los avisos de PDFium. La aplicación no necesita Python. Para comprobar el ZIP descomprimido en target/portátil ejecuta `python tools/smoke.py` tras generar las muestras.

```powershell
python -m pip install Pillow psutil reportlab imageio-ffmpeg
./tools/package.ps1 -Profile full
python tools/fixtures.py
python tools/movies.py
python tools/pdf_samples.py
cargo test --locked --release -- --include-ignored --test-threads=1
./tools/measure.ps1
```

Las muestras de prueba ocupan espacio en target/samples y necesitan enlaces duros NTFS. Las pruebas abren ventanas brevemente. Las capturas internas de prueba se generan en target. El caso visual de imagen usa el fondo img0.jpg de Windows cuando está disponible. [Método y resultados](MEDICIONES.md).

Para generar el instalador, instala Inno Setup 6.7.4 y ejecuta los siguientes comandos desde la raíz después de compilar el paquete.

~~~powershell
python tools/registry.py
ISCC.exe tools/setup.iss
~~~

El resultado se guarda en dist/voyager-Setup-x64.exe. Para probar el registro de extensiones en una ruta separada, compila con ISCC.exe /DTestBuild tools/setup.iss. Esta variante usa dist/sandbox y HKCU/Software/VoyagerSetupTest.

## Licencias

El código propio se publica sin una licencia de reutilización. Los componentes de terceros conservan sus licencias. Los paquetes incluyen PDFium-Licenses.zip y Codecs-Licenses.zip.

## Pendientes

Faltan, entre otros, el shader GPU de refracción y el acrílico del sistema, sombra exterior de ventana, adaptación completa al refresco e inercia, validación en Windows 11 y distintos DPI, exportación a resolución original de imágenes gigantes, calidad y estimación de JPEG, edición PDF persistente de marcas, formularios y enlaces interactivos, firmas, texto, lupa, selección OCR palabra a palabra, búsqueda OCR, compartir, impresión propia, detección completa de cambios externos, aislamiento de todos los códecs, accesibilidad y firma del instalador. La vista continua usa las páginas adyacentes y puede presentar saltos en documentos con tamaños de página distintos. La búsqueda salta a una página sin resaltar cada coincidencia.

