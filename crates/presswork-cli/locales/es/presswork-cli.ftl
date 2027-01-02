severity-error = error
severity-warning = advertencia
hint = sugerencia: { $hint }

project-not-found = La carpeta { $folder } no es un proyecto de Presswork. La carpeta de un proyecto contiene un archivo presswork.toml.
project-invalid = El archivo presswork.toml no es correcto: { $problem }
project-main-outside = El archivo principal { $file } debe estar en la carpeta del proyecto.
project-main-missing = El archivo principal { $file } no existe.
project-read = No se pudo leer { $file }. { $error }

pin-invalid = La versión fijada de Typst, { $pin }, no es válida.
pin-not-built-in = El proyecto necesita Typst { $pin }. La herramienta de línea de comandos solo tiene Typst { $version }, así que no puede compilar el proyecto.

profile-unknown = El proyecto no tiene ningún perfil de exportación con el nombre { $name }.

problem-on-page = Página { $page }: { $problem }
problem-resolution = La imagen tiene { $ppi } ppp. El perfil { $profile } exige { $minimum } ppp.
problem-alt = La imagen no tiene texto alternativo.
problem-heading-level = Un título de nivel { $level } sigue a un título de nivel { $previous }. Los lectores de pantalla usan los niveles para desplazarse por el documento.
problem-pdf-image = Esta imagen es un archivo PDF, y un archivo PDF/X-4 no puede contenerla. Conviértala en un archivo SVG.
problem-epub = El archivo EPUB no incluye este elemento: { $element }. Póngalo dentro de html.frame() para añadirlo como imagen.
problem-table-header = La tabla no tiene fila de encabezado. Añada table.header() con los nombres de las columnas.
problem-font = La familia tipográfica { $family } no está disponible. Typst usa otra tipografía.
problem-glyphs = Ninguna tipografía tiene estos caracteres: { $characters }
problem-page-size = La página mide { $width } × { $height } { $unit }. El perfil { $profile } exige { $needed_width } × { $needed_height } { $unit }.
problem-color = El documento usa el color { $color }. El perfil { $profile } solo permite { $permitted }.
problem-gradient = Un degradado usa el espacio de color { $space }. El perfil { $profile } solo permite { $permitted }.
problem-bleed = La página tiene un sangrado de { $bleed } { $unit }. El perfil { $profile } exige { $needed }.
problem-near-edge = El texto está a { $distance } { $unit } del borde de la página. El perfil { $profile } exige { $needed }.
problem-ink = El color tiene un { $percent } % de tinta. El perfil { $profile } permite un { $maximum } %.
problem-widow = La última línea de un párrafo queda sola al principio de una página o columna.
problem-orphan = La primera línea de un párrafo queda sola al final de una página o columna.
problem-hyphens = { $lines } líneas consecutivas terminan en guion.
problem-short-line = La última línea de un párrafo solo tiene { $characters ->
    [one] 1 carácter
   *[other] { $characters } caracteres
}.
problem-loose-line = Los espacios entre palabras de esta línea miden el { $spacing } % de su ancho normal.
problem-outside-margins = Este texto invade el margen { $distance } mm.
problem-grid = La línea de base de esta línea está { $offset } { $unit } por { $direction ->
    [above] encima
   *[below] debajo
} de la cuadrícula base.
problem-spelling = La palabra “{ $word }” no está en el diccionario ({ $language }).
spelling-missing = Presswork no tiene un diccionario para este idioma ({ $language }), así que no revisó la ortografía de este texto.
problem-style = El manual de estilo no permite “{ $text }”.
problem-style-replacement = { $message } Escriba “{ $replacement }”.
source-unused-variable = “{ $name }” no se usa en ninguna parte.
source-unused-import = Este archivo importa “{ $name }”, pero no lo usa.
source-unused-figure = El texto no contiene ninguna referencia a “{ $name }”.
source-repeated-label = Más de un lugar lleva la etiqueta “{ $name }”. Una referencia a ella es un error.
source-rule-without-effect = Esta regla no cambia nada. No hay contenido después de ella en su bloque ni en su archivo.
source-heading-without-space = Esta línea no es un título. Un título lleva un espacio después de “{ $name }”.
source-space-before-footnote = Este espacio separa el texto del número de la nota al pie.
source-lost-character = Typst interpreta “{ $name }” como marcado, así que el documento no lo muestra.
source-lost-label = “<{ $name }>” es una etiqueta, así que el documento no la muestra.
source-comment-in-text = “{ $name }” inicia un comentario, así que el documento no muestra el texto que sigue.
source-accidental-list = Esta línea empieza con “{ $name }”, así que se convierte en un elemento de lista.
source-quotes-in-string = En una cadena, las comillas quedan rectas y los guiones no se convierten en rayas. Use corchetes.
source-apostrophe-at-start = Typst muestra aquí una comilla de apertura y no un apóstrofo.
source-space-from-function = El salto de línea en este extremo de “{ $name }” pone un espacio junto a una palabra.
source-repeated-supplement = La referencia muestra su propia palabra, así que el texto contiene “{ $name }” dos veces.
source-typed-reference = “{ $name }” está escrito a mano y no cambia cuando cambian los números.
source-figure-without-caption = Esta figura no tiene pie, pero se cuenta, así que los pies se saltan un número. Ponga su numbering en none o escriba un pie.
source-typed-heading-number = Typst ya numera este título, así que muestra dos números.
source-rule-without-number = Esta regla solo muestra “{ $name }”, así que los títulos pierden sus números.
source-page-rule-in-text = Esta regla inicia una página nueva.
source-paragraph-rule-in-text = Esta regla divide el párrafo. Una regla para párrafos solo se aplica a párrafos completos.
source-hidden-name = Este nombre oculta la función “{ $name }” de Typst, y el archivo usa esa función.
source-manual-layout = Este espacio o este salto puede quedar en un lugar incorrecto después del próximo cambio.
source-hyphen-as-dash = Esto es un guion. La semirraya se escribe “--”.
source-space-before-unit = La línea puede cortarse entre el número y la unidad en “{ $name }”.
format-syntax = { $path } tiene un error de sintaxis, así que conserva su formato.
format-read = No se pudo leer { $path }. { $error }
style-error-file = El archivo del manual de estilo { $file } no es válido: { $problem }
style-error-missing = La regla { $rule } de { $file } no tiene texto ni patrón.
style-error-both = La regla { $rule } de { $file } tiene un texto y un patrón. Use solo uno de los dos.
style-error-empty = La regla { $rule } de { $file } tiene un texto o un patrón vacío.
style-error-pattern = El patrón de la regla { $rule } de { $file } no es válido: { $problem }.
colors-cmyk = CMYK, gris y tintas planas
colors-gray = colores grises

export-outside = El perfil { $profile } escribe { $path }. Esta ruta está fuera de la carpeta del proyecto.
export-failed = No se pudo exportar el perfil { $profile }. { $error }
export-write-failed = No se pudo escribir { $path }. { $error }

verify-no-folder = Presswork no encontró una carpeta para los validadores de archivos exportados. Indique una con --checkers.
verify-no-list = Presswork no pudo leer su lista de validadores. { $error }
verify-download = La descarga de { $program } ocupa { $size } MB.
verify-agrees = { $path } cumple { $standards } ({ $program } { $version }).
verify-missing = El archivo no declara que sea { $standards }.
verify-fault = { $count ->
    [0] { $message } ({ $rule })
    [one] Página { $pages }: { $message } ({ $rule })
   *[other] Páginas { $pages }: { $message } ({ $rule })
}
verify-failed = { $program } no comprobó { $path }. { $error }
verify-epub = EPUB 3

test-no-project = La carpeta { $folder } no tiene un archivo presswork.toml ni typst.toml.
test-none = La carpeta { $folder } no tiene pruebas de Python. Para añadirlas, use --set-up.
test-no-folder = Presswork no encontró una carpeta para Python y uv.
test-stopped = Las pruebas de Python se detuvieron. { $error }

team-no-token = PRESSWORK_SERVER tiene un valor, pero PRESSWORK_TOKEN no. Debe ser un token de acceso para el servidor.
team-no-server = PRESSWORK_TOKEN tiene un valor, pero PRESSWORK_SERVER no. Debe ser la dirección del servidor.
team-address = PRESSWORK_SERVER no es una dirección correcta. Debe empezar por https:// o http://.

publish-no-server = Asigne a PRESSWORK_SERVER la dirección del servidor y a PRESSWORK_TOKEN un token de acceso.
publish-no-organization = Usted no es administrador de ninguna organización en este servidor.
publish-unknown-organization = Usted no es administrador de { $names }.
publish-more-organizations = Usted es administrador de { $names }. Elija una con --organization.
publish-failed = No se pudo publicar el paquete. { $error }
publish-done = { $organization } ya tiene { $package }.

shop-data-missing = Los datos para las tiendas necesitan { $details }. Complete la tabla [publication] de presswork.toml.
shop-data-gap-isbn = un ISBN
shop-data-gap-title = un título
shop-data-gap-publisher = la editorial
shop-data-gap-published = la fecha de publicación
shop-data-no-pages = El documento no tiene páginas, así que Presswork no puede escribir los datos para las tiendas.
