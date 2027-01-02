app-title = Presswork

splash-fonts = Tipografías
splash-settings = Configuración
splash-dictionaries = Diccionarios
splash-pages = Páginas

window-minimize = Minimizar
window-maximize = Maximizar
window-restore = Restaurar
window-close = Cerrar

tool-hide = Ocultar

menu-new-project = Nuevo proyecto…
menu-new-window = Nueva ventana
menu-open-folder = Abrir carpeta…
menu-share = Subir al servidor…
menu-connect = Conectarse a un servidor…
menu-admin = Administración…
menu-account = Cuenta…
menu-support-bundle = Crear paquete de soporte…
members-role-administrator = Administrador
members-role-member = Miembro
members-remove = Quitar
members-remove-confirm = Quitar a { $name }
members-invites = Invitaciones pendientes
members-no-invites = No hay invitaciones pendientes.
members-valid-until = Válida hasta el { $date }
members-revoke = Revocar
members-revoke-confirm = Revocar la invitación
members-invite-title = Invitar a una persona
members-email-placeholder = Correo electrónico
members-make-invite = Crear invitación
members-invite-made = Entregue este token de invitación a { $email }. Es válido durante 7 días y para un solo uso.
members-invite-emailed = El servidor envió este token de invitación a { $email }. Es válido durante 7 días y para un solo uso.
members-copy = Copiar
members-copy-message = Copiar mensaje de invitación
members-invite-message =
    Tiene una invitación para unirse a { $organization } en Presswork.

    1. Instale Presswork desde getpresswork.github.io/presswork.
    2. Abra el enlace de invitación que aparece más abajo. Presswork se inicia y rellena la dirección del servidor y el token.
    3. Si el enlace no abre Presswork, inicie la aplicación. Seleccione Conectarse a un servidor… y después Usar una invitación. Pegue este mensaje en Token de invitación.
    4. Escriba su nombre y una contraseña de 12 caracteres o más. Seleccione Unirse.

    Enlace de invitación: { $link }

    Dirección del servidor: { $server }
    Token de invitación: { $token }

    La invitación es válida hasta el { $until } y para un solo uso.
admin-title = Administración
account-title = Cuenta
admin-group-account = Cuenta
admin-section-sessions = Sesiones
admin-section-tokens = Tokens de acceso
admin-section-password = Contraseña
admin-section-two-factor = Verificación en dos pasos
admin-section-email = Correo electrónico
account-sessions-note = Cada dispositivo en el que inicia sesión tiene una sesión propia. Cierre la sesión de los dispositivos que no use o no reconozca.
account-this-device = Este dispositivo
account-session-line = Inicio de sesión: { $created } · último uso: { $used }
account-session-end = Cerrar sesión
account-sign-out = Cerrar sesión en este dispositivo
account-tokens-note = Los scripts y los sistemas de integración continua usan tokens de acceso personales. Un token tiene todos los permisos de su cuenta. Revoque los tokens que no use.
account-token-name = Nombre del token, por ejemplo CI
account-token-make = Crear token
account-token-made = Copie ahora este token para { $name }. El servidor no volverá a mostrarlo.
account-token-line = Creado: { $created } · { $expires } · { $used }
account-token-until = válido hasta el { $date }
account-token-no-end = sin caducidad
account-token-used = último uso: { $date }
account-token-never = aún sin usar
account-token-revoke = Revocar
account-token-revoke-confirm = Revocar el token
account-no-tokens = No tiene tokens de acceso.
account-expiry-month = 30 días
account-expiry-quarter = 90 días
account-expiry-year = 1 año
account-expiry-never = Sin caducidad
account-password-note = La contraseña debe tener 12 caracteres o más. Al cambiarla, se cierra la sesión en los demás dispositivos y se revocan sus tokens de acceso.
account-password-current = Contraseña actual
account-password-new = Contraseña nueva
account-password-repeat = Repita la contraseña nueva
account-password-different = Las dos contraseñas nuevas no coinciden.
account-password-change = Cambiar contraseña
account-password-changed = Se cambió la contraseña, se cerró la sesión en los demás dispositivos y se revocaron sus tokens de acceso.
account-password-wrong = La contraseña actual no es correcta.
account-summary-note = El servidor puede enviarle un correo con todas las notificaciones sin leer. Una notificación solo se incluye si lleva una hora o más sin leer. El servidor envía estos correos únicamente si su administrador ha activado el correo electrónico.
account-summary-label = Resumen de notificaciones sin leer
account-summary-daily = Cada día
account-summary-weekly = Cada semana
account-summary-off = Ningún correo
account-summary-old-server = Este servidor no puede enviar correos de resumen. Pida al administrador que lo actualice.
account-two-factor-note = Con la verificación en dos pasos, el servidor pide después de la contraseña un código de la aplicación de autenticación de su teléfono. Así, quien conozca su contraseña no podrá iniciar sesión sin su teléfono.
account-two-factor-set-up = Configurar la verificación en dos pasos
account-two-factor-scan = Escanee este código QR con la aplicación de autenticación. Si no puede escanearlo, escriba en ella la clave de configuración. Después, escriba el código que muestre la aplicación.
account-two-factor-key = Clave de configuración
account-two-factor-code = Código de la aplicación de autenticación
account-two-factor-turn-on = Activar
account-two-factor-cancel = Cancelar
account-two-factor-on = La verificación en dos pasos está activada.
account-two-factor-off-note = Para desactivar la verificación en dos pasos, escriba un código de la aplicación de autenticación o un código de recuperación.
account-two-factor-turn-off = Desactivar
account-recovery-note = Guarde ahora estos códigos de recuperación en un lugar seguro. Si no tiene el teléfono a mano, puede iniciar sesión con uno de ellos. Cada código sirve una sola vez. El servidor no volverá a mostrarlos.
account-recovery-copy = Copiar códigos
admin-group-organization = Organización
admin-group-server = Servidor
admin-section-server = Servidor
admin-section-organizations = Organizaciones
admin-section-users = Usuarios
admin-section-jobs = Procesos
server-stat-version = Servidor de Presswork
server-stat-database = Versión de la base de datos
server-stat-started = Inicio
server-stat-organizations = Organizaciones
server-stat-users = Usuarios
server-stat-admins = Administradores del servidor
server-stat-sessions = Sesiones usadas en 30 días
server-stat-files = Archivos de la biblioteca
server-stat-storage = Espacio de la biblioteca
server-stat-queued = Procesos en espera
server-stat-running = Procesos en curso
server-stat-failed = Procesos fallidos
server-backups-title = Copias de seguridad
server-backups-off = Las copias de seguridad programadas están desactivadas. Defina backup_folder en la configuración del servidor para crear una copia cada día.
server-backups-on = Una copia de seguridad cada día a las { $time } UTC en { $folder }. El servidor conserva { $keep } archivos.
server-backups-none = Aún no hay ninguna copia de seguridad en la carpeta.
server-backups-last = { $count ->
    [one] 1 archivo: { $name } ({ $size }, { $date }).
   *[other] { $count } archivos. El último es { $name } ({ $size }, { $date }).
}
server-offsite-off = Las copias externas están desactivadas. Defina backup_s3_bucket en la configuración del servidor para enviar cada copia de seguridad a un almacenamiento de objetos.
server-offsite-on = El servidor envía cada copia de seguridad también al bucket { $bucket }.
server-offsite-none = Aún no hay ninguna copia en el bucket.
server-offsite-last = La última copia es { $name } ({ $size }, { $date }).
server-offsite-failed = La última copia falló: { $error }
server-org-new = Crear una organización
server-org-name = Nombre de la organización
server-org-admin = Correo electrónico del primer administrador
server-org-make = Crear organización
server-org-made = Entregue este token de invitación a { $email }, primer administrador de { $name }. Es válido durante 7 días y para un solo uso.
server-org-emailed = El servidor envió este token de invitación a { $email }, primer administrador de { $name }. Es válido durante 7 días y para un solo uso.
server-org-line = { $members ->
    [one] 1 miembro
   *[other] { $members } miembros
} · { $projects ->
    [one] 1 proyecto
   *[other] { $projects } proyectos
} · { $storage }
server-user-line = { $organizations ->
    [one] 1 organización
   *[other] { $organizations } organizaciones
}
server-user-admin-line = Administrador del servidor · { $organizations ->
    [one] 1 organización
   *[other] { $organizations } organizaciones
}
server-user-seen = último acceso: { $date }
server-user-signed-out = sin sesión iniciada
server-user-make-admin = Hacer administrador del servidor
server-user-make-admin-confirm = Hacer a { $name } administrador del servidor
server-user-remove-admin = Quitar rol del servidor
server-user-reset = Token de restablecimiento
server-reset-made = Entregue este token de restablecimiento a { $email }. Es válido durante 24 horas y para un solo uso.
server-reset-emailed = El servidor envió este token de restablecimiento a { $email }. Es válido durante 24 horas y para un solo uso.
server-jobs-none = No ha fallado ningún proceso.
server-job-line = { $kind } · { $attempts ->
    [one] 1 intento
   *[other] { $attempts } intentos
} · { $time }
admin-close = Cerrar
admin-section-overview = Resumen
admin-section-members = Miembros
admin-section-invites = Invitaciones
admin-section-house-style = Manual de estilo
house-style-note = Todos los proyectos del servidor usan estas reglas. Cada proyecto puede añadir reglas propias en el archivo presswork-style.toml.
house-style-changed = Último cambio: { $time }, { $name }.
house-style-save = Guardar
house-style-error-file = El texto no es TOML válido. { $problem }
house-style-error-missing = La regla { $rule } no tiene texto ni patrón.
house-style-error-both = La regla { $rule } tiene un texto y un patrón. Use solo uno de los dos.
house-style-error-empty = La regla { $rule } tiene un texto o un patrón vacío.
house-style-error-pattern = El patrón de la regla { $rule } no es válido: { $problem }.
admin-section-activity = Actividad
admin-show-all = Mostrar todo
admin-content = Proyectos y biblioteca
admin-stat-invites = Invitaciones pendientes
admin-stat-projects = Proyectos
admin-stat-documents = Documentos
admin-stat-open-tickets = Tickets abiertos
admin-stat-works = Obras de la biblioteca
admin-stat-files = Archivos de la biblioteca
admin-stat-storage = Espacio de la biblioteca
admin-files-in-progress = { $count ->
    [one] 1 archivo de la biblioteca espera el OCR.
   *[other] { $count } archivos de la biblioteca esperan el OCR.
}
admin-files-failed = { $count ->
    [one] Falló 1 archivo de la biblioteca. El espacio de trabajo Investigar muestra el problema.
   *[other] Fallaron { $count } archivos de la biblioteca. El espacio de trabajo Investigar muestra el problema de cada uno.
}
members-no-activity = No hay actividad administrativa.
audit-server-command = Un comando del servidor
audit-role-administrator = administrador
audit-role-member = miembro
audit-invite-made = { $actor } creó una invitación para { $subject } como { $role }.
audit-invite-revoked = { $actor } revocó la invitación de { $subject }.
audit-invite-accepted = { $subject } aceptó una invitación como { $role }.
audit-role-changed = { $actor } cambió el rol de { $subject } a { $role }.
audit-member-removed = { $actor } quitó a { $subject }.
audit-permission-requested = { $permission ->
    [see_price] { $actor } solicitó ver el precio de un ejemplar de { $project }.
    [use_claude] { $actor } solicitó usar Claude en { $project }.
   *[other] { $actor } solicitó un permiso en { $project }.
}
audit-permission-allowed = { $permission ->
    [see_price] { $actor } permitió a { $subject } ver el precio de un ejemplar de { $project }.
    [use_claude] { $project ->
        [none] { $actor } permitió a { $subject } usar Claude.
       *[other] { $actor } permitió a { $subject } usar Claude en { $project }.
    }
   *[other] { $actor } dio a { $subject } un permiso en { $project }.
}
audit-permission-refused = { $permission ->
    [see_price] { $actor } no permitió a { $subject } ver el precio de un ejemplar de { $project }.
    [use_claude] { $project ->
        [none] { $actor } no permitió a { $subject } usar Claude.
       *[other] { $actor } no permitió a { $subject } usar Claude en { $project }.
    }
   *[other] { $actor } denegó a { $subject } un permiso en { $project }.
}
audit-project-archived = { $actor } archivó el proyecto “{ $subject }”.
audit-project-deleted = { $actor } eliminó el proyecto “{ $subject }”.
audit-project-restored = { $actor } restauró el proyecto “{ $subject }”.
audit-package-archived = { $actor } archivó el paquete { $subject }.
audit-package-deleted = { $actor } eliminó el paquete { $subject } { $versions }.
audit-package-restored = { $actor } restauró el paquete { $subject } { $versions }.
audit-role-made = { $actor } creó el rol { $subject }.
audit-role-edited = { $actor } cambió el rol { $subject }.
audit-role-deleted = { $actor } eliminó el rol { $subject }.
audit-project-assigned = { $actor } asignó “{ $project }” a { $subject }.
audit-project-unassigned = { $actor } quitó a { $subject } de “{ $project }”.
audit-wiki-page-deleted = { $actor } eliminó la página de la wiki “{ $subject }”.
audit-wiki-page-restored = { $actor } restauró la página de la wiki “{ $subject }”.
audit-isbns-added = { $count ->
    [one] { $actor } añadió 1 ISBN.
   *[other] { $actor } añadió { $number } ISBN.
}
audit-isbn-taken = { $actor } asignó el ISBN { $subject } a “{ $project }”.
audit-isbn-freed = { $actor } liberó el ISBN { $subject }. Lo tenía “{ $project }”.
audit-isbn-removed = { $actor } eliminó el ISBN { $subject }.
support-title = Crear un paquete de soporte
support-intro = El paquete contiene este resumen y los últimos archivos de registro. Presswork sustituyó la ruta de su carpeta personal, las rutas de sus proyectos y las direcciones de correo electrónico. Revise el contenido antes de enviar el archivo a otra persona.
support-logs = Archivos de registro
support-no-logs = No hay archivos de registro.
support-save = Guardar…
support-cancel = Cancelar
support-saved = El paquete de soporte está en { $path }.
support-failed = No se pudo escribir el archivo.
menu-save = Guardar
menu-typst = Typst: versiones y diccionarios
menu-docs = Documentación de Typst
menu-packages = Paquetes de Typst
menu-settings = Configuración…
editor-title = Borrador
settings-title = Configuración
release-with-name = Presswork { $version } “{ $name }”
release-without-name = Presswork { $version }
release-prerelease = Preliminar
release-stage =
    { $stage ->
        [alpha] alfa { $number }
        [beta] beta { $number }
       *[other] versión candidata { $number }
    }
settings-scale = Tamaño
settings-colors = Colores
settings-islands = Islands
settings-adwaita = Adwaita
settings-cyanotype = Cianotipo
settings-high-contrast = Alto contraste
settings-language = Idioma
settings-language-system = Idioma del sistema
settings-language-english = English
settings-language-spanish = Español
settings-brightness = Claro u oscuro
settings-system = Igual que el sistema
settings-light = Claro
settings-dark = Oscuro
settings-editor = Editor
settings-vim = Usar teclas de Vim
settings-motion = Animar paneles y cuadros de diálogo
settings-busy = Avisar cuando el equipo esté ocupado
settings-autosave = Guardar el texto automáticamente
settings-personal-words = Abrir diccionario personal
settings-close = Cerrar
settings-appearance = Apariencia
settings-spelling = Ortografía
settings-dictionaries = Diccionarios…
settings-no-dictionary = No hay ningún diccionario instalado. Presswork no revisa la ortografía.
settings-languages = Presswork revisa la ortografía de: { $languages }.
settings-search = Buscar en la configuración
settings-nothing = Ningún ajuste contiene estas palabras.
menu-bold = Negrita
menu-italic = Cursiva
menu-comment = Comentar las líneas o quitar el comentario
menu-image = Imagen…
menu-larger = Ampliar la interfaz
menu-smaller = Reducir la interfaz
menu-usual-size = Mostrar la interfaz al 100 %
menu-table = Tabla…
menu-design = Diseño de página…
menu-math = Ecuación…

math-title-new = Insertar una ecuación
math-title-edit = Editar la ecuación
math-hint = Escriba la ecuación con la notación matemática de Typst o haga clic en un símbolo para insertarlo en el cursor.
math-structures = Estructuras
math-greek = Griego
math-operators = Operadores
math-relations = Relaciones
math-arrows = Flechas
math-sets = Conjuntos y lógica
math-block = En línea aparte
math-no-preview = Presswork no puede mostrar esta ecuación. Quizá contenga un nombre que solo existe en su documento.
math-cancel = Cancelar
math-insert = Insertar
math-save = Guardar
math-changed = Otra persona cambió esta ecuación. Cierre esta ventana y vuelva a abrir la ecuación.

design-title = Diseño de página
design-hint = Estas son las reglas set del inicio del archivo. Los campos vacíos usan el valor de Typst.
design-section-document = Documento
design-section-page = Página
design-document-title = Título
design-running-head = Encabezado
design-head-none = Ninguno
design-head-chapter = Título del capítulo
design-head-book = Títulos de libro y capítulo
design-section-text = Texto
design-section-paragraphs = Párrafos
design-section-lists = Listas
design-list-marker = Viñeta
design-list-indent = Sangría de viñetas
design-item-numbers = Numeración de listas
design-item-indent = Sangría de listas numeradas
design-section-headings = Títulos
design-paper = Papel
design-margin-top = Margen superior
design-margin-bottom = Margen inferior
design-margin-inside = Margen interior o izquierdo
design-margin-outside = Margen exterior o derecho
design-columns = Columnas
design-page-numbers = Números de página
design-font = Tipografía
design-text-size = Cuerpo de letra
design-language = Idioma
design-justify = Alineación
design-justify-on = Justificar el texto
design-leading = Interlineado
design-indent = Sangría de primera línea
design-heading-numbers = Numeración de títulos
design-code = Este valor lo define el código del archivo.
design-problem-count = Escriba 1 o más.
design-problem-length = Use 11pt o 0.65em.
design-problem-margin = Use 2cm o 10%.
design-cancel = Cancelar
design-save = Guardar
design-apply = Aplicar
image-title = Añadir una imagen
image-pick = Seleccionar una imagen
image-needs-project = Abra primero un proyecto para que Presswork pueda guardar la imagen en su carpeta.
image-caption = Pie de figura
image-caption-hint = Con un pie, la imagen recibe un número, por ejemplo Figura 1. El pie puede contener marcado de Typst.
image-caption-problem = En el pie hay un signo o un corchete sin cerrar.
image-alt = Descripción
image-alt-hint = Explique lo que muestra la imagen para quienes no pueden verla.
image-width = Ancho
image-width-automatic = Automático
image-cancel = Cancelar
image-insert = Insertar
design-needs-typst = Esta función modifica código de Typst. Abra primero un archivo de Typst.

table-title-new = Insertar una tabla
table-title-edit = Editar la tabla
table-hint = Las celdas pueden contener marcado de Typst. Presione Tab para pasar a la celda siguiente o Enter para bajar a la de abajo.
table-row-add = Añadir fila
table-column-add = Añadir columna
table-row-remove = Quitar la fila
table-column-remove = Quitar la columna
table-header = La primera fila es el encabezado
table-merge = Combinar celdas
table-merge-hint = Haga clic en dos celdas para combinar el bloque que abarcan, o en una celda combinada para dividirla. Haga clic de nuevo en Combinar celdas para volver a escribir.
table-align-left = Alinear la columna a la izquierda
table-align-center = Centrar la columna
table-align-right = Alinear la columna a la derecha
table-width = Ancho de la columna, por ejemplo 4cm, 25% o 1fr
table-cancel = Cancelar
table-insert = Insertar
table-save = Guardar
table-changed = Otra persona cambió esta tabla. Cierre esta ventana y vuelva a abrir la tabla.
table-not-editable = El editor de tablas no puede modificar esta tabla porque contiene líneas, comentarios o código. Cámbiela en el código.

vim-normal = Normal
vim-insert = Insertar
vim-visual = Visual
vim-visual-line = Línea visual
menu-logs = Registro
menu-quit = Salir
menu-close = Cerrar
menu-find = Buscar…
menu-bar-about = Acerca de Presswork
menu-bar-services = Servicios
menu-bar-hide = Ocultar Presswork
menu-bar-hide-others = Ocultar otros
menu-bar-show-all = Mostrar todo
menu-bar-quit = Salir de Presswork
menu-bar-file = Archivo
menu-bar-edit = Edición
menu-bar-format = Formato
menu-bar-book = Libro
menu-bar-view = Visualización
menu-bar-window = Ventana
menu-bar-help = Ayuda
menu-bar-undo = Deshacer
menu-bar-redo = Rehacer
menu-bar-cut = Cortar
menu-bar-copy = Copiar
menu-bar-paste = Pegar
menu-bar-select-all = Seleccionar todo
menu-bar-zoom = Zoom
menu-bar-all-to-front = Traer todo al frente
shortcut = Ctrl+{ $key }
shortcut-mac = Cmd+{ $key }
shortcut-shift = Ctrl+Shift+{ $key }
shortcut-shift-mac = Shift+Cmd+{ $key }

server-title = Conectarse a un servidor
server-address = Dirección del servidor
server-address-placeholder = https://press.example.com
server-email = Correo electrónico
server-password = Contraseña
server-sign-in = Iniciar sesión
server-signing-in = Iniciando sesión…
server-cancel = Cancelar
server-close = Cerrar
server-sign-out = Cerrar sesión
server-problem-expired = La sesión ha terminado. Inicie sesión de nuevo.
server-signed-in-title = Conectado a un servidor
server-signed-in = Ha iniciado sesión en { $server } como { $user }.
server-no-projects = No hay proyectos. Un administrador de la organización puede crear uno.
server-no-projects-admin = No hay proyectos. Cree el primero con Nuevo proyecto.
server-project-no-folder = No se encontró una carpeta para los archivos del proyecto.
server-project-problem = El servidor no hizo el cambio. { $problem }
server-invite-title = Unirse con una invitación
server-reset-title = Definir una contraseña nueva
server-invite-token = Token de invitación
server-reset-token = Token de restablecimiento
server-name = Su nombre
server-new-password = Contraseña nueva
server-invite-hint = Escriba 12 caracteres o más. Si ya tiene una cuenta en este servidor, escriba su contraseña.
server-password-hint = Escriba 12 caracteres o más.
server-code = Código de la aplicación de autenticación
server-code-hint = Escriba el código de 6 cifras de la aplicación de autenticación o uno de sus códigos de recuperación.
server-join = Unirse
server-set-password = Definir contraseña
server-busy = Espere…
server-have-invite = Usar una invitación
server-have-reset = Usar un token de restablecimiento
server-forgot = Olvidé mi contraseña
server-forgot-title = Obtener un token de restablecimiento
server-send-reset = Enviar token de restablecimiento
server-reset-sent = Si la dirección de correo tiene una cuenta, el servidor le ha enviado un token de restablecimiento. Escriba el token y una contraseña nueva.
server-back = Volver al inicio de sesión
server-password-changed = Se cambió la contraseña. Inicie sesión con la nueva.
server-problem-token = El token no es correcto. Copie completo el token que le dio el administrador.
server-problem-signed-in = Ya ha iniciado sesión. Para usar el enlace, cierre la sesión.
server-problem-address = La dirección del servidor debe empezar por http:// o https://.
server-problem-unreachable = No se pudo establecer conexión con el servidor. Compruebe que la dirección sea correcta.
server-problem-status = El servidor respondió con el estado { $status }.
server-answer-wrong-credentials = El correo electrónico o la contraseña no son correctos.
server-answer-wrong-code = El código no es correcto.
server-answer-mail-off = Este servidor no puede enviar correos electrónicos. Pida un token de restablecimiento a un administrador.
server-answer-forbidden = No tiene permiso para usar esta función.
server-answer-link-not-valid = El enlace ya se usó, ha caducado o no existe.
server-answer-not-found = El elemento no existe.
server-answer-internal = El servidor no puede completar la solicitud.

your-tasks-title = Mis tareas
your-tasks-project = Tareas del proyecto
your-tasks-empty = No tiene tareas ni tickets abiertos.
your-tasks-no-tasks = No tiene tareas abiertas.
your-tasks-no-ticket-list = Este servidor no puede mostrar la lista de sus tickets. Actualice el servidor a la versión más reciente.
your-tasks-tickets = Tickets
your-tasks-late = Atrasada · { $date }
your-tasks-today = Vence hoy
your-tasks-finish = Marcar como hecha
your-tasks-open-again = Marcar como pendiente
your-tasks-due = Vence el { $date }
your-tasks-old-server = Este servidor no puede mostrar la lista de sus tareas. Actualice el servidor a la versión más reciente.
tasks-number = Tarea { $number }
tasks-list = Lista
tasks-board = Tablero
tasks-calendar = Calendario
tasks-month-before = Anterior
tasks-month-now = Este mes
tasks-month-after = Siguiente
tasks-no-date = Sin fecha límite
tasks-more = { $count } más
tasks-empty = Este proyecto no tiene tareas. Añada la primera.
tasks-placeholder = Nueva tarea
tasks-add = Añadir
tasks-open = Abrir
tasks-to-do = Por hacer
tasks-in-progress = En curso
tasks-done = Hecho
tasks-change-text = Cambiar el texto
tasks-text-title = Título
tasks-text-description = Descripción
tasks-text-save = Guardar
tasks-text-cancel = Cancelar
tasks-delete = Eliminar
confirm-cancel = Cancelar
tasks-keep = Conservar la tarea
tasks-confirm-delete = Eliminar la tarea y sus comentarios
tasks-assign = Asignar a
tasks-nobody = Nadie
tasks-state = Estado
tasks-due = Fecha límite
tasks-due-today = Hoy
tasks-due-tomorrow = Mañana
tasks-due-week = En una semana
tasks-due-remove = Quitar
tasks-comments = Comentarios
tasks-comments-old-server = Este servidor no puede guardar comentarios de las tareas. Actualice el servidor a la versión más reciente.
tasks-comment-count = { $count ->
    [one] 1 comentario
   *[other] { $count } comentarios
}
tasks-comment-placeholder = Escriba un comentario
tasks-comment = Comentar
tasks-due-set = Fijar
tasks-due-invalid = Escriba la fecha así: { $form }, por ejemplo { $example }. Deje el campo vacío para quitarla.
tasks-checklist = Lista de comprobación
tasks-checklist-count = { $done } de { $count }
tasks-checklist-placeholder = Nuevo punto
tasks-checklist-add = Añadir
tasks-checklist-done = Marcar como hecho
tasks-checklist-not-done = Marcar como no hecho
tasks-checklist-change = Cambiar el texto
tasks-checklist-delete = Eliminar
tasks-checklist-by = { $name }, { $time }
tasks-templates = Plantillas
tasks-start-template = Empezar con una plantilla

templates-title = Plantillas de tareas
templates-back = Volver a las tareas
templates-ready = De Presswork
templates-own = De su organización
templates-publication = Fecha de publicación
templates-publication-note = Presswork calcula las fechas límite a partir de esta fecha. Si el campo está vacío, las tareas no tienen fecha límite.
templates-use = { $count ->
    [one] Añadir 1 tarea
   *[other] Añadir { $count } tareas
}
templates-days = { $days ->
    [0] El día de la publicación
    [one] 1 día antes
   *[other] { $days } días antes
}
templates-items = { $count ->
    [one] 1 punto
   *[other] { $count } puntos
}
templates-new = Nueva plantilla
templates-from-project = Plantilla con estas tareas
templates-change = Cambiar
templates-copy = Hacer una copia
templates-delete = Eliminar
templates-keep = Conservar la plantilla
templates-confirm-delete = Eliminar la plantilla
templates-name = Nombre
templates-tasks = Tareas
templates-tasks-note = Escriba cada tarea en su propia línea. Antes del título, escriba los días que faltan para la publicación y dos puntos, por ejemplo 90: Corrección de estilo. Empiece un punto de la lista de comprobación con un guion, y una línea de la descripción con >.
templates-count = { $count ->
    [one] 1 tarea
   *[other] { $count } tareas
}
templates-save = Guardar
templates-cancel = Cancelar
templates-taken = Ya existe una plantilla con este nombre. Escriba otro nombre.
templates-old-server = Este servidor no puede guardar plantillas. Actualice el servidor a la versión más reciente.

plan-problem-days = Línea { $line }: el número de días es demasiado grande.
plan-problem-title = Línea { $line }: la tarea no tiene título.
plan-problem-first = Línea { $line }: escriba una tarea antes de su lista de comprobación y su descripción.
plan-book = Libro
plan-book-tasks =
    300: Manuscrito completo
    - Todos los capítulos
    - Permisos para las imágenes y las citas largas
    - Páginas preliminares y finales
    270: Edición de contenido
    210: Corrección de estilo
    - Libro de estilo
    - Nombres, fechas y números
    - Notas y bibliografía
    180: Respuestas del autor o la autora
    165: Composición de las páginas
    - Diseño de página
    - Encabezados
    - Índice
    150: Primera prueba
    - Números de página y referencias cruzadas
    - Pies de figura y tablas
    - División de palabras y últimas líneas cortas
    130: Correcciones
    125: Índice analítico
    120: Cubierta
    - ISBN y código de barras
    - Ancho del lomo
    - Texto de la contracubierta
    115: Prueba final
    100: Archivos para la imprenta
    - Comprobación del PDF de impresión
    - Prueba de la imprenta
    90: Libro electrónico
    - Comprobación con EPUBCheck
    - Descripciones de las imágenes
    60: Ejemplares para reseñas
    0: Publicación
plan-issue = Número de una publicación periódica
plan-issue-tasks =
    90: Encargar los artículos
    60: Todos los borradores recibidos
    45: Editar los artículos
    - Datos y nombres
    - Extensión
    30: Imágenes y pies de figura
    - Permisos
    21: Composición
    - Índice
    - Números de página
    14: Prueba
    10: Aprobar las páginas
    7: Archivos para la imprenta
    0: Publicación
plan-report = Informe
plan-report-tasks =
    60: Borrador completo
    45: Revisión
    30: Edición
    - Cifras y fuentes
    - Nombres
    20: Composición
    - Figuras y tablas
    - Descripciones de las imágenes
    10: Prueba
    3: Aprobación
    0: Publicación

library-title = Biblioteca · { $organization }
library-add-source = Añadir una fuente
library-sort = Ordenar las obras
library-sort-title = Por título
library-sort-creator = Por autor
library-sort-year = Por año
library-find-pages = Buscar en las páginas
library-filter = Filtrar por título, autor, año o clave
library-count = { $shown } de { $all }
library-no-match = Ninguna obra contiene todas estas palabras.
library-filter-pages = Buscar las palabras en las páginas
library-dismiss = Cerrar el mensaje
library-select-hint = Seleccione una obra para ver sus datos.
library-back = Todas las obras
library-all-quotations = Todas las citas textuales
library-has-file = Tiene un archivo PDF
library-copy-key = Copiar la clave de cita
library-editions = Ediciones
library-edition-plain = Edición
library-add = Añadir PDF…
library-add-file = Añadir su PDF…
library-cite-work = Citar obra
library-cite-needs-document = Abra un proyecto y cite después la obra en él.
library-cite-no-work = Esta obra no está en la lista. Abra de nuevo el espacio de trabajo Investigar y cítela después.
library-cite-unreadable = No se pudo leer library.yml en la carpeta del proyecto, así que la obra no se citó. Corrija el archivo y vuelva a citar la obra.
library-cite-add-file = No se pudo cambiar la llamada de la bibliografía en { $file }. Añada a esa llamada el archivo library.yml de la carpeta del proyecto.
library-lookup = Añadir por DOI o ISBN…
library-lookup-title = Añadir por DOI o ISBN
library-lookup-placeholder = DOI o ISBN, por ejemplo 978-0-88179-206-5
library-lookup-note = Presswork envía únicamente este número: a doi.org si es un DOI o a openlibrary.org si es un ISBN.
library-lookup-add = Buscar y añadir
library-lookup-wait = Presswork está consultando este número en el servicio.
library-lookup-invalid = No es un DOI ni un ISBN válido. Revise el número e inténtelo de nuevo.
library-lookup-missing = El servicio no conoce este número. Revíselo o añada la obra manualmente.
library-lookup-failed = La búsqueda falló. Revise la conexión de red e inténtelo de nuevo.
library-import = Importar…
library-importing = Presswork está añadiendo las obras a la biblioteca.
library-imported = Obras añadidas: { $added }. Obras que ya estaban en la biblioteca: { $skipped }.
library-import-unread = Entradas que no se pudieron leer: { $count } ({ $keys }).
library-import-problem = No se pudo leer el archivo. { $reason }
library-search-placeholder = Palabras de las páginas
library-search = Buscar
library-pages-hint = Escriba palabras y presione Enter. El servidor busca las páginas que las contienen todas.
library-searching = El servidor está buscando las palabras en las páginas.
library-works = Obras
library-quotations = Citas textuales
quotations-check-again = Comprobar de nuevo las citas textuales
quotations-checking = El servidor está comparando las citas textuales con la biblioteca.
quotations-empty = El documento no contiene citas textuales de obras de la biblioteca. Escriba la referencia después de cada cita textual, por ejemplo “Buen papel” @field-notes[p. 12].
quotations-select = Seleccione una cita textual para compararla con la página.
quotations-count = { $problems } de { $all } por revisar
quotation-correct = Correcta
quotation-other-words = Palabras distintas
quotation-other-page = Página distinta
quotation-not-found = No encontrada
quotation-no-text = Sin texto
quotation-correct-detail = Las palabras coinciden con la página { $page }.
quotation-other-words-detail = Algunas palabras son distintas en la página { $page }.
quotation-other-page-detail = Las palabras están en la página { $page }, no en la página citada.
quotation-not-found-detail = La edición de referencia no contiene estas palabras.
quotation-no-text-detail = La biblioteca no tiene el texto de esta obra. Añada un archivo a su edición de referencia.
quotation-in-document = En el documento
quotation-on-page = En la página { $page }
quotation-go = Ir al texto
quotation-read = Leer la página { $page }
quotation-use-page = Usar la página { $page }
quotation-changed = La referencia cambió después de la comprobación. Compruebe de nuevo las citas textuales.
library-try-again = Reintentar
library-empty = La biblioteca no tiene obras. Añada el primer archivo PDF.
library-no-hits = Ninguna página contiene todas estas palabras.
library-hit-page = p. { $page }
library-show-work = Mostrar la obra
library-cite = Citar
library-read = Leer
reader-back = Biblioteca
reader-not-pdf = No se pudo leer este archivo PDF.
picture-not-read = Typst no puede leer esta imagen.
reader-page-count = de { $pages }
reader-page-place = ({ $page } de { $pages })
reader-find = Buscar en el archivo
reader-matches = { $current } de { $count }
reader-no-matches = Sin resultados
reader-searching = Buscando
reader-highlight = Resaltar
reader-comment = Comentar
library-source-gone = Esta fuente ya no está en la biblioteca.
reader-notes = Notas
notes-empty = Seleccione texto en una página y haga clic en Resaltar o Comentar. Aquí aparecen también las notas que comparte su equipo.
notes-page = Página { $page }
notes-private = Nadie más ve esta nota.
notes-write = Escribir un comentario
notes-edit = Editar
notes-open = Abrir el comentario
notes-share = Compartir con el equipo
notes-share-new = Compartir con el equipo
notes-unshare = Hacer privada
notes-delete = Eliminar
notes-delete-confirm = Eliminar la nota
notes-cite = Citar
notes-save = Guardar
notes-cancel = Cancelar
notes-placeholder = Un comentario sobre este texto
notes-reply = Responder
notes-reply-placeholder = Escriba una respuesta
notes-reply-delete = Eliminar la respuesta
notes-replies = { $count ->
    [one] 1 respuesta
   *[other] { $count } respuestas
}
notes-more-replies = { $count ->
    [one] 1 respuesta anterior
   *[other] { $count } respuestas anteriores
}
reader-beside = Mostrar junto al texto
reader-detach = Abrir en su propia ventana
editor-join-lines = Unir las líneas
reader-insert = Insertar el texto
reader-insert-page = Insertar la página
reader-no-text = Esta página no tiene texto que insertar.
reader-scan = Esta página es una imagen sin texto.
reader-recognize = Leer el texto
reader-recognize-files = Presswork está descargando los archivos para el reconocimiento de texto (12 MB)…
reader-recognizing = Presswork está leyendo el texto de la página…
reader-recognize-failed = No se pudo iniciar el reconocimiento de texto. { $reason }
reader-text = Texto reconocido
reader-text-page = Texto de la página { $page }
reader-text-doubts = { $count } por revisar
reader-text-none = Nada por revisar
reader-text-printed = El texto de esta página no viene de un reconocimiento de texto.
reader-text-previous = Palabra dudosa anterior
reader-text-next = Palabra dudosa siguiente
reader-text-copy = Copiar el texto de la página
reader-text-words = Nada
reader-text-change = Cambiar
reader-text-keep = Mantener
reader-text-put-back = Deshacer
reader-text-changed-by = { $name }, { $day }
reader-text-one-line = Seleccione palabras de una sola línea para cambiarlas.
reader-text-old-server = Este servidor no puede guardar correcciones. Actualice el servidor a la versión más reciente.
reader-text-wrong-file = El archivo scan-fixes.toml tiene un error. Corríjalo y cambie la palabra de nuevo.
reader-text-dictionary = Añadir un diccionario…
reader-text-no-dictionary = Presswork no tiene un diccionario para este idioma. Solo encuentra cifras y signos incorrectos.
reader-copy = Copiar
reader-cite-page = Citar esta página
reader-cite-quotation = Citar el texto
reader-contents = Contenido del archivo
reader-go-back = Volver a la página { $page }
reader-go-to-page = Ir a la página { $page }
reader-zoom-in = Acercar
reader-zoom-out = Alejar
reader-fit-width = Ajustar al ancho
reader-fit-page = Ajustar a la página
reader-previous-match = Resultado anterior
reader-next-match = Resultado siguiente
reader-open-link = Abrir el enlace
reader-copy-link = Copiar la dirección
reader-lift = Extraer una tabla
reader-lift-hint = Dibuje un marco alrededor de la tabla, con su título y sus notas.
reader-lift-failed = No se creó la imagen de la tabla. Dibuje el marco de nuevo.
library-add-edition = Añadir edición…
library-other-edition = No es la edición de referencia
library-standard = Edición de referencia
library-make-standard = Usar como referencia
library-translators = Traducción de { $names }
library-page-numbers = Números de página…
library-page-map-title = Números de página de { $title }
library-page-map-empty = Los números de página proceden del archivo PDF.
library-correction = La página { $page } del PDF es la página impresa { $label }
library-correction-page = Página del PDF
library-correction-start = Página impresa
library-style-arabic = 1, 2, 3
library-style-lower-roman = i, ii, iii
library-style-upper-roman = I, II, III
library-correction-add = Añadir corrección
library-correction-remove = Quitar
library-page-map-save = Guardar
library-pages = { $pages ->
    [one] 1 página
   *[other] { $pages } páginas
}, { $text } con texto
library-page-count = { $pages ->
    [one] 1 página
   *[other] { $pages } páginas
}
library-reading = El servidor está leyendo el texto de las páginas.
library-recognizing = El servidor está reconociendo con OCR el texto de las páginas escaneadas.
library-failed = El servidor no puede leer el texto del archivo.
library-no-file = Sin archivo
library-form-title = Título
library-form-creators = Autores
library-form-creators-example = Tolstói, León; Maude, Louise
library-form-year = Año
library-form-publisher = Editorial
library-form-language = Idioma
library-form-translators = Traductores
library-form-translators-example = Maude, Louise; Maude, Aylmer
library-form-new-work = Añadir { $file }
library-form-new-edition = Nueva edición de { $title }: { $file }
library-form-key = Clave de cita
library-form-add = Añadir
library-form-cancel = Cancelar
library-uploading = Presswork está subiendo el archivo y leyendo sus páginas.
library-too-large = El archivo supera los 64 MiB. Seleccione uno más pequeño.

chat-toggle = Chat
chat-title = Chat · { $organization } · #{ $channel }
chat-empty = Aún no hay mensajes. Escriba el primero.
chat-placeholder = Escriba un mensaje
chat-send = Enviar
chat-too-long = { $count ->
    [one] El mensaje es demasiado largo. Elimine 1 carácter.
   *[other] El mensaje es demasiado largo. Elimine { $count } caracteres.
}
chat-new-channel = Nombre del canal
chat-add-channel = Añadir un canal
chat-make-channel = Añadir
chat-cancel = Cancelar
chat-private = Privado
chat-members = Miembros: { $names }
chat-add-member = Añadir a una persona
chat-remove-member = Quitar a una persona
chat-leave = Salir
chat-channels = Canales
chat-direct = Mensajes directos
chat-message-person = Escribir a una persona
chat-title-direct = Chat · { $organization } · { $channel }
chat-reply = Responder
chat-replies = { $count ->
    [one] 1 respuesta
   *[other] { $count } respuestas
}
chat-thread-title = Hilo en #{ $channel }
chat-thread-back = Volver al canal
chat-thread-placeholder = Escriba una respuesta
chat-attach = Adjuntar un archivo
chat-save-file = Guardar…
chat-file-too-large = El archivo supera los 64 MB. Presswork no puede enviarlo.
chat-file-saved = Presswork guardó { $name }.
chat-file-not-saved = No se pudo guardar el archivo: { $reason }

unsaved-title = ¿Guardar los cambios en { $file }?
unsaved-body = Si no los guarda, los cambios se perderán.
unsaved-save = Guardar
unsaved-discard = No guardar
unsaved-cancel = Cancelar

workspace-home = Inicio
workspace-plan = Planificar
workspace-research = Investigar
workspace-write = Escribir
workspace-translate = Traducir
workspace-review = Revisar
workspace-typeset = Componer
workspace-publish = Publicar

workspace-home-description = Este espacio de trabajo muestra sus proyectos recientes y el punto de partida de su trabajo.
home-open-folder = Abrir carpeta…
home-new-project = Nuevo proyecto…
home-connect = Conectarse a un servidor…
home-scratchpad = Borrador
home-search = Buscar en los proyectos
home-no-match = Ningún proyecto contiene estas palabras.
home-on-computer = En este equipo
home-on-server = { $organization } · { $server }
home-documents = { $count ->
    [one] 1 documento
   *[other] { $count } documentos
}
home-no-recent = Cree un proyecto o abra una carpeta que tenga archivos de Typst. Para probar Typst sin un proyecto, abra el Borrador.
archive-open = Archivo
archive-title = Archivo de { $organization }
archive-empty = El archivo está vacío.
archive-archived = Archivados
archive-deleted = Eliminados
archive-draft = Borrador
archive-archived-by = { $person ->
    [none] Archivado el { $date }
   *[other] Archivado por { $person }, { $date }
}
archive-deleted-by = { $person ->
    [none] Se conserva hasta el { $until }.
   *[other] Se conserva hasta el { $until }. Eliminado por { $person }.
}
archive-restore = Restaurar
archive-close = Cerrar
archive-old-server = Este servidor tiene una versión anterior de Presswork, sin archivo.
archive-move = Mover al archivo
archive-moved = “{ $name }” está en el archivo.
archive-delete = Eliminar…
archive-delete-archived = Eliminar
archive-delete-project = ¿Eliminar el proyecto “{ $name }”?
archive-delete-package = ¿Eliminar el paquete “{ $name }”?
archive-delete-body = Desaparecerá para todas las personas de { $organization }. Un administrador puede restaurarlo desde el archivo hasta el { $until }.
archive-delete-draft = ¿Eliminar el borrador de "{ $name }"?
archive-delete-draft-body = Las versiones publicadas se conservan. Un administrador puede restaurar el borrador desde el archivo hasta el { $until }.
archive-delete-cancel = Cancelar
archive-delete-confirm = Eliminar
archive-to-trash = Mover a la papelera…
archive-trash-title = ¿Mover “{ $name }” a la papelera?
archive-trash-body = La carpeta { $folder } irá a la papelera del sistema con todos sus archivos. Podrá restaurarla desde allí.
archive-trash-confirm = Mover a la papelera
archive-trash-error = No se pudo mover “{ $name }” a la papelera. La carpeta sigue en su lugar.
archive-project-gone = El proyecto “{ $name }” ya no está en el servidor. Durante un año después de eliminarlo, un administrador puede restaurarlo.
home-pages = { $count ->
    [one] 1 página
   *[other] { $pages } páginas
}
home-missing = La carpeta ya no está ahí.
home-remove = Quitar de la lista
home-rename = Cambiar el nombre
home-project-name = Nombre del proyecto
home-opened-today = Abierto hoy
home-opened = Abierto el { $date }
home-waiting = Para usted
home-waiting-all = Mostrar todo
home-waiting-none = No tiene nada pendiente.
home-waiting-problem = No se cargaron sus tareas.
home-unread =
    { $count ->
        [one] 1 mensaje sin leer
       *[other] { $count } mensajes sin leer
    }
home-news = Novedades de Presswork
home-news-in = Nuevo en { $version }
home-news-close = Cerrar
home-show-all = Mostrar los { $count } proyectos
home-tasks =
    { $count ->
        [one] { $done } de 1 tarea
       *[other] { $done } de { $count } tareas
    }
home-no-tasks = Sin tareas
home-tickets =
    { $count ->
        [one] 1 ticket
       *[other] { $count } tickets
    }
home-no-changes = Sin cambios todavía
home-changed = { $person }, { $time }
home-folder-missing = No se encontró la carpeta { $folder }. Quite el proyecto de la lista o vuelva a abrir la carpeta.
start-no-project = El archivo { $file } no pertenece a un proyecto de Presswork. Abra la carpeta del proyecto.
start-missing = No se encontró { $path }.
start-link-not-valid = El enlace no es un enlace de Presswork correcto. Pida uno nuevo al administrador.
workspace-plan-description = Conéctese a un servidor y abra un proyecto para ver sus tareas.
workspace-research-description = Conéctese a un servidor y abra un proyecto para ver su biblioteca.
local-chapters = Capítulos
local-no-chapters = El documento no tiene títulos.
local-before = Antes del primer capítulo
local-page = Página { $page }
local-sources = Fuentes
local-no-sources = El proyecto no tiene archivos PDF ni bibliografía.
local-open-project = Abra un proyecto para trabajar sin servidor.
local-book = Libro
local-words = Palabras
local-pages = Páginas
local-chapter-count = Capítulos
workspace-write-description = Este espacio de trabajo muestra la estructura, el editor y la vista previa de su proyecto.
workspace-translate-description = Este espacio de trabajo muestra el texto original y su traducción en paralelo.
workspace-review-description = Este espacio de trabajo muestra las pruebas, los comentarios, los tickets y las sugerencias.
workspace-typeset-description = Este espacio de trabajo muestra las herramientas de diseño de página, las tipografías y los resultados de la comprobación preliminar.
workspace-publish-description = Este espacio de trabajo muestra los perfiles de exportación, los resultados de la validación y las publicaciones.

status-no-project = Ningún proyecto abierto
status-not-saved = Sin guardar
place-computer = En este equipo
place-synced = Sincronizado
place-syncing = Sincronizando
place-offline = Sin conexión
place-refused = No sincronizado
place-tip-computer = { $name } está solo en este equipo. Nadie más lo ve.
place-tip-share = { $name } está solo en este equipo. Nadie más lo ve. Haga clic para subirlo a { $server }.
place-tip-synced = { $server } tiene todos los cambios de { $name }.
place-tip-syncing = Presswork está obteniendo de { $server } la versión más reciente de { $name }.
place-tip-offline = Presswork no puede conectarse al servidor y sigue intentándolo. Sus cambios en { $name } esperan en este equipo.
place-tip-refused = Las versiones de { $server } y de este Presswork no son compatibles. Sus cambios en { $name } esperan en este equipo.
place-tip-signed-out = Su sesión en { $server } ha terminado. Sus cambios en { $name } esperan en este equipo hasta que inicie sesión de nuevo.
status-server-none = No conectado
status-server-live = { $server } · { $user }
status-server-connecting = { $server } · Conectando
status-server-offline = { $server } · Sin conexión
status-server-incompatible = { $server } · No compatible
status-server-signed-out = { $server } · Sesión cerrada
status-server-tip-none = No hay conexión con ningún servidor. Haga clic para conectarse.
status-server-tip-live = Conectado a { $server } como { $user }. Haga clic para abrir su cuenta.
status-server-tip-connecting = Presswork se está conectando a { $server } como { $user }. Haga clic para abrir su cuenta.
status-server-tip-offline = Presswork no puede conectarse a { $server } y sigue intentándolo. Sus cambios esperan en este equipo. Haga clic para abrir su cuenta.
status-server-tip-older = Conectado a { $server } como { $user }. El servidor tiene una versión anterior de Presswork. Haga clic para abrir su cuenta.
status-server-tip-incompatible = Las versiones de { $server } y de este Presswork no son compatibles. Sus cambios esperan en este equipo. Haga clic para abrir su cuenta.
status-server-tip-signed-out = Su sesión en { $server } ha terminado. Sus cambios esperan en este equipo. Haga clic para iniciar sesión de nuevo.
server-is-older = { $server } tiene una versión anterior de Presswork. Algunas funciones no estarán disponibles hasta que su administrador la actualice.
server-too-old = La versión de Presswork de { $server } es demasiado antigua para este Presswork. Sus cambios esperan en este equipo hasta que su administrador la actualice.
server-app-too-old = Este Presswork es demasiado antiguo para { $server }. Sus cambios esperan en este equipo hasta que actualice Presswork.
server-try-again = Reintentar
people-title = Seguir la vista de
people-more = +{ $more }
people-all = { $count } personas tienen abierto este archivo.
people-follow = Seguir la vista de { $name }.
people-stop-following = Dejar de seguir a { $name }.
people-follows-you = { $name } sigue su vista.
tickets-toggle = Tickets
tickets-title = Tickets
tickets-add = Añadir un ticket
tickets-empty = Este archivo no tiene tickets abiertos.
tickets-placeholder = Problema o pregunta
tickets-send = Enviar
tickets-cancel = Cancelar
tickets-reply-placeholder = Escriba una respuesta
tickets-reply = Responder
tickets-resolve = Resolver
tickets-resolved = Resuelto
tickets-reopen = Reabrir
tickets-next-edition = Mover a la próxima edición
tickets-show-resolved = Mostrar los tickets resueltos
tickets-detached = Se eliminó el texto de este ticket: “{ $quote }”
tickets-select-text = Seleccione primero el texto del ticket.
tickets-click-page = Haga clic en un punto de la página.
tickets-assignee = Asignado a { $name }
tickets-assign = Asignar a
tickets-nobody = Nadie
tickets-elsewhere = En los demás archivos
tickets-mentioned-in = Mencionado en
related-toggle = Relacionado
related-title = Relacionado
related-section = En { $title }
related-start = Antes del primer título
related-tickets = Tickets de este texto
related-references = Tareas y tickets en los comentarios
related-citations = Obras citadas
related-empty = Aún no hay tickets, tareas ni fuentes relacionados con esta parte.
related-not-in-library = No está en la biblioteca
related-editions = { $count ->
    [one] 1 edición
   *[other] { $count } ediciones
}
reference-ticket = #{ $number } · Ticket · { $state }
reference-task = #{ $number } · Tarea · { $state }
reference-page = #{ $number } · Página
reference-open = Abierto
reference-resolved = Resuelto
reference-to-do = Por hacer
reference-in-progress = En curso
reference-done = Hecha
reference-assigned = Asignado a { $name }
reference-due = Vence el { $date }
reference-mentioned = Mencionado en { $tickets }
reference-missing = #{ $number } no es un ticket, una tarea ni una página de esta organización.
history-show-text = Texto
history-show-pages = Páginas
history-pages-working = Presswork está comparando las páginas.
history-pages-same = Las páginas no han cambiado.
history-pages-engine = Para comparar páginas se necesitan el motor de Typst integrado y las páginas compuestas del documento.
history-pages-failed = No se pudo componer el texto de esta revisión.
history-pages-count = Páginas distintas: { $count }
history-page = Página { $page }
history-page-added = Página { $page } (nueva)
history-page-removed = Página { $page } (eliminada)
history-page-none = Ninguna página
history-revision = Revisión
history-now = Ahora
offline-toggle = Por enviar: { $count }
offline-title = Cambios por enviar
offline-send-now = Enviar ahora
offline-discard = Descartar
offline-waiting = A la espera de la conexión.
offline-refused = El servidor rechazó el cambio: { $reason }
offline-new-ticket = Nuevo ticket sobre “{ $quote }”
offline-comment = Respuesta: { $text }
offline-change-ticket = Cambio de un ticket
offline-new-task = Nueva tarea: { $title }
offline-change-task = Cambio de una tarea
offline-delete-task = Eliminación de una tarea
offline-add-item = Nuevo punto de la lista: { $text }
offline-change-item = Cambio de un punto de la lista
offline-delete-item = Eliminación de un punto de la lista
offline-task-comment = Comentario: { $text }
offline-chat-message = Mensaje de chat: { $text }
inbox-toggle = Bandeja de entrada
inbox-title = Bandeja de entrada
inbox-empty = No tiene notificaciones.
inbox-read-all = Marcar todo como leído
inbox-assigned = { $name } le asignó un ticket
inbox-mentioned = { $name } le mencionó en un ticket
inbox-replied = { $name } escribió una respuesta
inbox-chat-mentioned = { $name } le mencionó en el chat
inbox-chat-replied = { $name } respondió en un hilo del chat
inbox-note-replied = { $name } respondió a una nota de la biblioteca
inbox-note-mentioned = { $name } le mencionó en una nota de la biblioteca
inbox-proof-commented = { $name } comentó una prueba
inbox-proof-place = { $project } · { $proof }, página { $page }
inbox-task-assigned = { $name } le asignó una tarea
inbox-task-mentioned = { $name } le mencionó en una tarea
inbox-task-commented = { $name } comentó una tarea
inbox-permission-requested = { $permission ->
    [see_price] { $name } quiere ver el precio de un ejemplar
    [use_claude] { $name } quiere usar Claude
   *[other] { $name } solicita un permiso que esta versión de Presswork no conoce
}
inbox-permission-day = { $permission ->
    [see_price] { $name } le permite ver el precio de un ejemplar durante un día
    [use_claude] { $name } le permite usar Claude durante un día
   *[other] { $name } le dio un permiso durante un día
}
inbox-permission-week = { $permission ->
    [see_price] { $name } le permite ver el precio de un ejemplar durante una semana
    [use_claude] { $name } le permite usar Claude durante una semana
   *[other] { $name } le dio un permiso durante una semana
}
inbox-permission-refused = { $permission ->
    [see_price] { $name } no le permite ver el precio de un ejemplar
    [use_claude] { $name } no le permite usar Claude
   *[other] { $name } denegó un permiso
}
inbox-allow-day = Permitir un día
inbox-allow-week = Permitir una semana
inbox-refuse = Denegar
inbox-answered-day = Permitido durante un día.
inbox-answered-week = Permitido durante una semana.
inbox-answered-refused = Denegado.
inbox-project-gone = El proyecto no está en el servidor o usted no puede verlo.

open-folder = Abrir carpeta…
open-folder-title = Abrir la carpeta de un proyecto
new-project-title = Seleccionar o crear una carpeta para el nuevo proyecto
new-project-heading = Nuevo proyecto
new-project-hint-here = Presswork crea los archivos en { $folder }. El nombre de la carpeta es el título.
new-project-hint = Presswork crea los archivos en la carpeta que seleccione. El nombre de la carpeta es el título.
new-project-cancel = Cancelar
new-project-folder = Seleccionar una carpeta…
new-project-place = Ubicación
new-project-computer = En este equipo
new-project-name = Nombre
new-project-tasks = Tareas
new-project-no-tasks = Sin tareas
new-project-tasks-missing = El proyecto está en el servidor, pero sus tareas no. Abra Planificar y añádalas desde una plantilla.
new-project-hint-server = Presswork crea el proyecto en el servidor. Todas las personas de la organización pueden abrirlo.
new-project-make = Crear proyecto
new-project-busy = Espere…
share-heading = Subir el proyecto al servidor
share-hint = Presswork copia los archivos a un proyecto nuevo en el servidor y lo abre. Todas las personas de la organización pueden abrirlo. La carpeta de este equipo se conserva, pero no recibe los cambios posteriores.
share-put = Subir al servidor
share-refused = Estos archivos no llegaron al servidor: { $files }. Vuelva a añadirlos con Añadir archivos…
template-empty = En blanco
template-empty-description = Un archivo con un título.
template-book = Libro
template-book-description = Páginas A5, portada, tabla de contenido y un archivo por capítulo.
template-article = Artículo
template-article-description = Páginas A4, resumen, secciones numeradas y lista de obras.
template-report = Informe
template-report-description = Páginas A4, portada, tabla de contenido y una tabla numerada.

project-error-no-manifest = { $folder } no es un proyecto de Presswork. La carpeta de un proyecto contiene un archivo presswork.toml.
project-error-no-typst = Esta carpeta no tiene archivos de Typst. Use Nuevo proyecto para empezar uno en ella.
project-adopt = Esta carpeta tiene archivos de Typst, pero no un archivo presswork.toml. Presswork puede añadirlo con { $main } como archivo principal.
project-adopt-button = Convertir en proyecto
crash-notice = La última vez, Presswork se cerró por un error. Un paquete de soporte ayuda a encontrar la causa.
crash-support-bundle = Crear paquete de soporte
recovery-notice = Presswork se cerró con texto sin guardar en { $files }. Ese texto se ha recuperado. Guárdelo para conservarlo.
recovery-use-saved = Usar los archivos guardados
recovery-delete-question = Se eliminará el texto sin guardar de { $files }. Esta acción no se puede deshacer.
recovery-delete = Eliminar el texto sin guardar
update-available = Presswork { $version } está disponible.
update-open-page = Abrir la página de la versión
project-error-invalid-manifest = No se pudo abrir { $folder }. Su archivo presswork.toml no es correcto: { $problem }
project-error-main-outside = El archivo principal debe estar en la carpeta del proyecto.
project-error-main-missing = El archivo principal { $file } no existe.
project-error-read = No se pudo leer { $file }: { $reason }.
project-error-not-text = { $file } no es texto UTF-8. Guárdelo como UTF-8 en otro editor y vuelva a abrir { $folder }.
project-open-manifest = Abrir presswork.toml
project-make-here = Crear un proyecto aquí
save-error = No se pudo guardar { $file }.
save-error-full = No se pudo guardar { $file }. El disco está lleno.
save-error-refused = No se pudo guardar { $file }. No tiene permiso para modificar este archivo.
save-error-other = No se pudo guardar { $file }: { $reason }
outside-files-changed = Otro programa modificó { $files }. Su texto está sin guardar. Para sustituir el texto del disco por el suyo, guárdelo. Presswork conserva el texto del otro programa como versión anterior.
outside-file-gone = Otro programa quitó { $file } o le cambió el nombre. Su texto está sin guardar. Para volver a escribir el archivo, guárdelo.
outside-use-disk = Usar el texto del disco

busy-computer = Otros programas mantienen ocupado su equipo. Sus proyectos y las herramientas pueden funcionar con más lentitud.
busy-hide = No volver a mostrar
suggestions-moved = Las sugerencias de { $file } no coinciden con el archivo, porque este cambió fuera de Presswork. Presswork las movió a { $path }.
suggestions-read-error = No se pudieron leer las sugerencias de { $file }. { $error }
suggest-toggle = Sugerir
suggest-toggle-tip = Registrar sus cambios como sugerencias ({ $shortcut })
suggestion-accept = Aceptar la sugerencia
suggestion-reject = Rechazar la sugerencia
suggestion-accept-all = Aceptar todas las sugerencias
suggestion-reject-all = Rechazar todas las sugerencias
suggestion-accept-detail = Presswork conserva el texto insertado y quita el texto eliminado.
suggestion-reject-detail = Presswork quita el texto insertado y conserva el texto eliminado.
suggestion-insertion-tip = Inserción de { $author } · { $time }
suggestion-deletion-tip = Eliminación de { $author } · { $time }
suggestion-unknown-author = un autor desconocido
status-position = Línea { $line }, columna { $column }
status-words = { $count ->
    [one] { $words } palabra
   *[other] { $words } palabras
}
status-words-selected = { $selected } de { $words } palabras
status-compiled = Compilado en { $milliseconds } ms
status-not-compiled = { $count ->
    [one] Sin compilar: 1 error
   *[other] Sin compilar: { $count } errores
}
status-compile-runs = Typst está compilando el texto…
status-compile-slow = Typst tarda mucho en compilar el texto
status-compile-slow-note = La vista previa muestra el texto anterior. Esta compilación es mucho más lenta de lo habitual. Revise sus últimos cambios por si contienen un bucle infinito. Presswork iniciará una nueva compilación después de su próximo cambio.

preview-empty = La vista previa muestra las páginas después de la primera compilación.
preview-error = Línea { $line }: { $message }
preview-error-in-file = { $file }, línea { $line }: { $message }
preview-error-without-line = { $message }
preview-old-pages = Las páginas corresponden al último texto correcto.
preview-page-list = Mostrar la lista de páginas
preview-spreads = Mostrar páginas enfrentadas
preview-guides = Mostrar las guías
preview-problem-marks = Mostrar los problemas de composición
preview-smaller = Reducir
preview-larger = Ampliar
preview-fit-width = Ajustar al ancho
preview-detach = Abrir la vista previa en su propia ventana
preview-attach = Volver a poner la vista previa junto al texto
preview-menu-source = Ir al texto
preview-menu-comment = Comentar aquí
preview-menu-lock = Bloquear esta página
preview-menu-unlock = Desbloquear esta página
preview-needs-typst = Este proyecto necesita Typst { $pin }, que no está instalado.
preview-invalid-pin = La versión de Typst fijada en presswork.toml no es válida. Corríjala para ver la vista previa.
preview-program-error = No se pudo ejecutar el programa de Typst. { $error }
preview-jump-other-file = El texto está en el archivo { $file }. Abra el proyecto para editarlo.
preview-jump-needs-engine = Un clic en las páginas lleva al texto solo con el motor de Typst integrado. Este proyecto usa otra versión de Typst.
definition-other-file = La definición está en el archivo { $file }. Abra el proyecto para editarlo.
definition-in-library = { $name } forma parte de la biblioteca de Typst.
definition-in-python = { $name } forma parte de Python o de un paquete instalado.
definition-local-package = { $package } no está en este equipo.
window-title = { $file } · { $name } – Presswork
preview-window-title = Vista previa · { $name }
preview-window-title-scratch = Vista previa

label-kind-heading = Título
label-kind-figure = Figura
label-kind-table = Tabla
label-kind-code = Código
label-kind-equation = Ecuación
label-kind-other = Elemento con etiqueta
completion-label-page = { $kind }, página { $page }
completion-label-text = { $place }: { $text }

find-placeholder = Buscar
replace-placeholder = Reemplazar
find-count = { $current } de { $total }
find-total = { $total ->
    [one] 1 resultado
   *[other] { $total } resultados
}
find-none = Sin resultados
find-invalid = Patrón inválido
find-match-case = Distinguir mayúsculas
find-whole-word = Palabra completa
find-pattern = Expresión regular
find-previous = Resultado anterior (Shift+Enter)
find-next = Resultado siguiente (Enter)
find-close = Cerrar (Esc)
find-toggle-replace = Mostrar u ocultar Reemplazar
replace-one = Reemplazar
replace-all = Reemplazar todo

files-title = Archivos
tool-needs-server = Este panel necesita un documento de un servidor.
files-toggle = Archivos
files-open = Abrir
files-new = Nuevo archivo
files-add = Añadir archivos…
files-add-title = Añadir archivos al proyecto
files-name-placeholder = Ruta, por ejemplo capitulos/dos.typ
files-rename = Cambiar nombre
files-delete = Eliminar
files-delete-title = ¿Eliminar { $file }?
files-delete-body = Presswork mueve el archivo a la papelera del sistema. Podrá restaurarlo desde allí.
files-delete-body-shared = El archivo desaparecerá para todas las personas del proyecto.
files-delete-confirm = Eliminar
files-cancel = Cancelar
files-path-invalid = { $file } no se puede usar como nombre de archivo. Use una ruta de la carpeta del proyecto, por ejemplo capitulos/dos.typ.
files-exists = Ya hay un archivo con el nombre { $file } en el proyecto.
files-make-error = No se pudo crear { $file }.
files-read-error = No se pudo leer { $file }.
files-not-text = { $file } no es texto UTF-8, así que el editor no puede mostrarlo. Guárdelo como UTF-8 en otro programa.
files-from-library = Presswork genera { $file } a partir de la biblioteca de la organización. Cambie las obras en Investigar.
files-only-on-server = { $file } es un archivo del servidor y no un texto compartido. Aquí puede leerlo, pero no modificarlo.
files-rename-error = No se pudo cambiar el nombre de { $file }.
files-paths-changed = Presswork cambió las rutas en { $count ->
    [one] 1 archivo
   *[other] { $count } archivos
}.
files-delete-error = No se pudo mover { $file } a la papelera. El archivo sigue en el proyecto.

pane-preview = Vista previa
pane-preview-of = Vista previa de { $file }
pane-source = Fuente
pane-docs = Documentación
pane-packages = Paquetes
pane-history = Historial
history-placeholder = Describa esta revisión, por ejemplo “Primeras pruebas”.
history-save = Guardar revisión
history-empty = Este proyecto no tiene revisiones. Guarde la primera.
history-changes = Cambios desde: { $message }
history-no-changes = El documento no ha cambiado desde esta revisión.
history-counts = { $added ->
    [one] 1 línea añadida
   *[other] { $added } líneas añadidas
}, { $removed ->
    [one] 1 línea eliminada
   *[other] { $removed } líneas eliminadas
}
history-back = Volver
history-edits = Historial de edición
history-edits-empty = El documento no tiene cambios guardados.
history-step = Paso { $step } de { $count }
history-earlier = Anterior
history-later = Posterior
history-restore = Restaurar este texto como sugerencias
history-step-no-changes = Este paso no cambió ninguna línea.
versions-empty = Este archivo no tiene versiones anteriores. Presswork conservará la primera cuando cambie el texto.
versions-of = Versiones de { $file } en este equipo
versions-more-words = { $count ->
    [one] 1 palabra más que ahora
   *[other] { $count } palabras más que ahora
}
versions-fewer-words = { $count ->
    [one] 1 palabra menos que ahora
   *[other] { $count } palabras menos que ahora
}
versions-changes = Cambios desde: { $time }
versions-no-changes = El texto no ha cambiado desde esta versión.
versions-unreadable = No se pudo leer esta versión.
pane-preview-in-window = La vista previa está en su propia ventana.

packages-search = Buscar en los paquetes de Typst
packages-unavailable = La lista de paquetes no está disponible.
packages-failed = No se pudo obtener la lista de paquetes: { $error }
packages-retry = Reintentar
packages-count = { $found } de { $total }
packages-more = La lista muestra los primeros { $shown }. Escriba más palabras para encontrar un paquete.
packages-authors = Autores
packages-license = Licencia
packages-compiler = Typst
packages-compiler-version = { $version } o posterior
packages-versions = Versiones
packages-tested = Prueba
packages-works = Funciona en Typst { $typst }
packages-other-pages = Funciona en Typst { $typst }. Algunas páginas difieren de las del Typst oficial.
packages-fails = No funciona en Typst { $typst }
packages-not-tested = Sin probar en Typst { $typst }
packages-insert = Insertar import
packages-copy = Copiar import
packages-repository = Repositorio
packages-own = Mis paquetes
packages-add-folder = Añadir una carpeta de paquete
packages-remove-folder = Quitar de la lista
packages-folder-broken = Esta carpeta ya no es un paquete: { $error }
packages-not-a-package = { $folder } no es un paquete de Typst: { $error }
packages-folders-not-saved = No se pudieron guardar sus carpetas de paquetes: { $error }
packages-readme-missing = El paquete no tiene un archivo README.
packages-readme-failed = No se pudo obtener el README: { $error }
packages-team-failed = No se pudieron obtener los paquetes del equipo: { $error }
packages-publish = Publicar en { $team }
packages-team-none = No hay paquetes.
packages-team-has-version = { $team } ya tiene esta versión.
packages-version-taken = El equipo ya tuvo esta versión con otros archivos. Asigne un nuevo número de versión al paquete en typst.toml.
packages-published = Publicado
packages-published-by = { $date }, por { $name }
packages-delete = Eliminar esta versión
packages-keep = Conservar el paquete
packages-confirm-delete = Eliminar la versión { $version } para el equipo
packages-edit = Editar
packages-use = Usar en este libro
packages-draft = Hay un borrador de la próxima versión.
packages-delete-draft = Eliminar el borrador…
packages-git = Paquetes de Git
packages-add-git = Añadir un paquete de Git
packages-git-address = Dirección del repositorio
packages-git-example = https://example.org/imprenta/membrete
packages-git-add = Añadir
packages-git-get = Descargar
packages-git-newest = Obtener la versión más reciente
packages-git-runs = Presswork está obteniendo el paquete.
packages-git-remove = Quitar del proyecto
packages-git-no-project = Los paquetes de Git figuran en el archivo del proyecto. Abra primero un proyecto.
git-package-asks = Este proyecto usa { $packages } de { $places }.
git-package-get = Descargar
git-package-failed = Presswork no pudo obtener { $packages } de { $places }. { $problem }
git-package-unsaved = Guarde primero presswork.toml. Presswork escribe el paquete en ese archivo.
git-package-not-written = Presswork no puede escribir el paquete en presswork.toml: { $error }
git-not-installed = Git no está en este equipo. Instálelo e inténtelo de nuevo.
git-no-access = El repositorio no existe, o es privado y Git no puede iniciar sesión en él.
git-too-slow = El repositorio no respondió a tiempo.
git-refused = Mensaje de Git: { $error }.
git-no-versions = El repositorio no tiene ninguna etiqueta con una versión, por ejemplo v1.0.0.
git-no-version = El repositorio no tiene la versión { $version }. La más reciente es { $newest }.
git-other-package = La etiqueta { $tag } contiene el paquete { $name } { $version }.
git-not-a-package = El repositorio no es un paquete de Typst: { $error }.
git-not-saved = Presswork no puede guardar el paquete: { $error }.
git-no-answer = La descarga se detuvo antes de terminar.
git-address-protocol = La dirección debe empezar por https:// o ssh://.
git-address-form = Esta no es la dirección de un repositorio.
git-address-password = Quite el nombre y la contraseña de la dirección. Git los pide cuando usted lo usa.
package-no-manifest = La carpeta no tiene un archivo typst.toml.
package-manifest = El archivo typst.toml no es correcto: { $detail }
package-name = “{ $detail }” no es un nombre de paquete correcto. Use letras minúsculas, cifras y guiones.
package-version = “{ $detail }” no es una versión correcta. Use tres números, por ejemplo 1.0.0.
package-no-entrypoint = typst.toml indica el archivo { $detail } como inicio del paquete, pero el archivo no existe.
package-exclude = La lista exclude de typst.toml tiene un error: { $detail }
package-too-large = El paquete es demasiado grande. Los límites son 10 000 archivos y 256 MB.
package-not-read = No se pudo leer el paquete: { $detail }

draft-title = Borrador de "{ $package }"
draft-version = Versión
draft-publish = Publicar
draft-publishing = Publicando…
draft-published = { $package } { $version } está publicado.
draft-try = Vista previa en un libro…
draft-about = Cada libro conserva su versión del paquete hasta que una persona la cambie.
draft-about-member = Un administrador publica el borrador como la próxima versión.
draft-newer = La versión { $version } se publicó sin los cambios de este borrador. El borrador no tiene los cambios de esa versión.
draft-other-name = typst.toml tiene otro nombre de paquete. Este borrador solo puede publicar "{ $detail }".
draft-old-server = Este servidor tiene una versión anterior de Presswork, sin borradores.
draft-wait = Los textos del proyecto todavía están llegando del servidor. Inténtelo de nuevo cuando estén aquí.
draft-books-title = Vista previa de "{ $package }" en un libro
draft-books-none = No hay ningún libro para mostrar.
draft-books-here = Este equipo
draft-books-cancel = Cancelar
draft-in-book = Este libro usa el borrador de "{ $package }".
draft-stop = Detener
draft-no-export = Las páginas usan un borrador. Haga clic en Detener en el aviso sobre el borrador y luego exporte.
draft-new-version = { $package } { $version } está publicado. Este libro usa { $used }.
draft-use-version = Usar la versión nueva
draft-version-used = El libro usa ahora { $package } { $version }.

docs-title = Documentación de Typst
docs-intro = Esta es la referencia de Typst { $version }, la versión incluida en Presswork. Seleccione una página o busque una función o un tipo.
docs-search = Buscar en la documentación
docs-back = Atrás
docs-forward = Adelante
docs-contents = Contenido
docs-none = Ninguna página coincide con la búsqueda.
docs-kind-function = Función
docs-kind-type = Tipo
docs-kind-module = Módulo
docs-parameters = Parámetros
docs-members = Definiciones
docs-returns = Devuelve { $types }
docs-default = Valor predeterminado: { $value }
docs-required = Obligatorio
docs-positional = Posicional
docs-variadic = Variádico
docs-settable = Admite set
docs-category-foundations = Fundamentos
docs-category-model = Modelo
docs-category-text = Texto
docs-category-math = Matemáticas
docs-category-symbols = Símbolos
docs-category-layout = Maquetación
docs-category-visualize = Visualización
docs-category-introspection = Introspección
docs-category-data-loading = Carga de datos
docs-category-pdf = PDF
docs-category-html = HTML
docs-category-svg = SVG
docs-category-png = PNG
docs-category-bundle = Bundle

menu-focus = Modo sin distracciones
focus-leave = Presione { $shortcut } para salir del modo sin distracciones.
menu-rename-label = Cambiar nombre de etiqueta…
menu-format = Dar formato al archivo
menu-lock-pages = Bloquear páginas…
menu-correction = Añadir a la próxima edición
lock-title = Bloquear páginas
lock-note = Bloquee las páginas que ya estén correctas. Si un cambio altera una página bloqueada, el cambio se conserva y un aviso se lo indica.
lock-hint = Escriba números de página, por ejemplo 1-48, 52.
lock-not-valid = Escriba números de página del { $first } al { $last }, por ejemplo 1-48, 52.
lock-lock = Bloquear
lock-unlock = Desbloquear
lock-close = Cerrar
lock-none = No hay páginas bloqueadas.
lock-pages = Bloqueadas: { $pages }
lock-changed = { $count ->
    [one] La página { $pages } está bloqueada y ha cambiado.
   *[other] Las páginas { $pages } están bloqueadas y han cambiado.
}
lock-edited = { $count ->
    [one] El último cambio alteró la página { $pages }.
   *[other] El último cambio alteró las páginas { $pages }.
}
lock-notice = { $count ->
    [one] Ha cambiado la página bloqueada { $pages }.
   *[other] Han cambiado las páginas bloqueadas { $pages }.
}
lock-renew = Bloquear como están ahora
lock-undo = Deshacer el cambio
lock-show = Mostrar la página
gap-figure = { $name }
gap-figure-without-name = La figura siguiente
gap-heading = El título “{ $name }”
gap-table = La tabla siguiente
gap-equation = La ecuación siguiente
gap-list = La lista siguiente
gap-code = El bloque de código siguiente
gap-other = El bloque siguiente
gap-block = { $next } necesita { $need } mm y quedan { $left } mm libres.
gap-block-with-heading = { $next } y el título “{ $heading }” deben estar en la misma página. Necesitan { $need } mm y quedan { $left } mm libres.
gap-block-unknown = { $next } no cabe. Quedan { $left } mm libres.
gap-rest = { $next } continúa en la página siguiente porque la parte que sigue no cabe. Quedan { $left } mm libres.
gap-line = La línea siguiente necesita { $need } mm y quedan { $left } mm libres.
gap-lines = Las líneas siguientes deben permanecer juntas. Necesitan { $need } mm y quedan { $left } mm libres.
gap-lines-with-heading = El título “{ $heading }” debe estar en la misma página que el texto que lo sigue. Juntos necesitan { $need } mm y quedan { $left } mm libres.
gap-footnote = La línea siguiente tiene una nota al pie, y la línea y la nota no caben juntas. Quedan { $left } mm libres.
gap-floats = Las figuras anteriores a este punto deben ir primero y no caben. El código tiene aquí un flush.
gap-column-break = El código tiene aquí un salto de columna.
gap-page-break = La página siguiente empieza por un salto de página. El salto también puede venir de la plantilla, por ejemplo antes de un capítulo.
gap-document-end = Aquí termina el documento.
gap-show = Mostrar en el código
lock-needs-project = Para bloquear páginas, abra un proyecto que tenga páginas en la vista previa.
format-other-file = Presswork solo puede dar formato a archivos de Typst y de Python.
format-error = Presswork no puede dar formato a un archivo con un error de sintaxis. Corrija primero el error.
format-same = El archivo ya tiene el formato estándar.
format-suggestions = Presswork no puede dar formato a un archivo con sugerencias. Primero acéptelas o rechácelas y desactive el modo de sugerencias.
menu-cover = Cubierta del libro…

book-details-open = Datos del libro…
book-details-title = Datos del libro
book-details-hint = Los libros electrónicos, la cubierta y las tiendas usan estos datos. Presswork los escribe en presswork.toml.
book-details-publisher = Editorial
book-details-isbn = ISBN del libro impreso
book-details-isbn-hint = El código de barras de la cubierta usa este número.
book-details-ebook-isbn = ISBN del libro electrónico
book-details-ebook-isbn-hint = La mayoría de las tiendas exige un número distinto para el libro electrónico.
book-details-published = Fecha de publicación
book-details-published-hint = Un año, un mes o un día.
book-details-subjects = Materias
book-details-subjects-hint = Separe las materias con comas.
book-details-description = Descripción
book-details-description-hint = Las tiendas muestran este texto junto al libro.
book-details-rights = Derechos
book-details-problem-isbn = Este ISBN no es correcto. Revise sus 13 cifras.
book-details-problem-same = El libro electrónico necesita un número propio. Use otro ISBN.
book-details-problem-date = Escriba la fecha así: 2027, { $month } o { $day }.
book-details-shops = Para las tiendas
book-details-subtitle = Subtítulo
book-details-persons = Personas
book-details-persons-hint = Una persona en cada línea. Si la persona no es autora, escriba primero su función, por ejemplo «editor: Ann Field».
book-details-thema = Códigos Thema
book-details-thema-hint = Los códigos de materia para las tiendas de la mayoría de los países. Separe los códigos con comas.
book-details-bisac = Códigos BISAC
book-details-bisac-hint = Los códigos de materia para las tiendas de Estados Unidos y Canadá.
book-details-prices = Precio del libro impreso
book-details-prices-hint = Un importe y un código de moneda para cada país.
book-details-ebook-prices = Precio del libro electrónico
book-details-problem-thema = Un código tiene letras mayúsculas y cifras.
book-details-problem-bisac = Un código tiene tres letras y seis cifras.
book-details-problem-price = Escriba cada precio así: 24.00 EUR.
book-details-problem-role = Las funciones son author, editor, translator, illustrator, photographer, foreword, introduction y afterword.
book-details-failed = No se pudieron guardar los datos. { $error }
book-details-needs-project = Abra primero un proyecto. Los datos del libro están en su archivo presswork.toml.
book-details-take = Tomar un número
book-details-none-free = La organización no tiene ningún ISBN libre.
book-details-cancel = Cancelar
book-details-save = Guardar

cover-dialog-title = Cubierta del libro
cover-dialog-hint = Presswork escribe estos valores en { $file }. Para otro diseño, cambie ese archivo en el editor.
cover-title = Título
cover-subtitle = Subtítulo
cover-author = Autor
cover-blurb = Contracubierta
cover-blurb-hint = El texto puede contener marcado de Typst.
cover-isbn = ISBN
cover-isbn-hint = La contracubierta lleva un código de barras con este número.
cover-price = Código de precio
cover-price-hint = Para América del Norte. 51999 equivale a 19,99 dólares estadounidenses.
cover-width = Ancho de página
cover-height = Alto de página
cover-bleed = Sangrado
cover-paper = Papel
cover-paper-own = Otro papel
cover-paper-kdp-white = Amazon KDP, blanco
cover-paper-kdp-cream = Amazon KDP, crema
cover-paper-kdp-color = Amazon KDP, color prémium
cover-paper-lulu = Lulu, tapa blanda
cover-paper-ingram-white-50 = IngramSpark, blanco de 50 lb
cover-paper-ingram-white-70 = IngramSpark, blanco de 70 lb
cover-paper-ingram-creme = IngramSpark, crema
cover-paper-ingram-groundwood = IngramSpark, papel de pasta mecánica
cover-paper-ingram-color-50 = IngramSpark, color estándar de 50 lb
cover-paper-ingram-color-70 = IngramSpark, color estándar de 70 lb
cover-paper-ingram-premium = IngramSpark, color prémium
cover-paper-ingram-ultra = IngramSpark, color ultraprémium
cover-paper-pages = IngramSpark no imprime un libro con este número de páginas en este papel. Seleccione otro papel.
cover-sheet = Grosor de la hoja
cover-sheet-hint = Consulte a la imprenta. Una hoja tiene dos páginas.
cover-extra = Ancho adicional
cover-extra-hint = Algunas imprentas suman este ancho a cada lomo para la propia cubierta.
cover-colors = Colores
cover-colors-own = Colores del archivo
cover-colors-blue = Azul
cover-colors-green = Verde
cover-colors-red = Rojo
cover-colors-yellow = Amarillo
cover-colors-black = Negro
cover-colors-white = Blanco
cover-problem-title = La cubierta necesita un título.
cover-problem-blurb = En este texto hay un signo o un corchete sin cerrar.
cover-problem-isbn = Este ISBN no es correcto. Revise sus 13 cifras.
cover-problem-price = El código de precio tiene cinco cifras.
cover-problem-length = Use 3mm o 0.125in.
cover-problem-file = El archivo de la cubierta tiene un error. Cierre este cuadro de diálogo y corrija el archivo en el editor.
cover-spine = El lomo mide { $width } mm de ancho.
cover-pages = El libro tiene { $pages ->
    [one] 1 página
   *[other] { $pages } páginas
}. Cada exportación vuelve a medir el lomo.
cover-cancel = Cancelar
cover-save = Guardar
cover-profile-name = Cubierta
cover-needs-project = Abra primero un proyecto. La cubierta es un archivo del proyecto.
cover-file-taken = Este cuadro de diálogo no puede leer el archivo cover.typ del proyecto. Cambie la cubierta en el editor. Si quiere una cubierta nueva, cambie el nombre de ese archivo y vuelva a abrir el cuadro de diálogo.
rename-title = Cambiar el nombre de la etiqueta { $name }
rename-places = Lugares: { $places }. Archivos: { $files }.
rename-not-valid = Use solo letras, cifras y los caracteres - _ : y .
rename-end = No ponga : ni . al final.
rename-taken = El documento ya tiene la etiqueta { $name }.
rename-save = Cambiar nombre
rename-cancel = Cancelar
rename-needs-label = Coloque el cursor en una etiqueta, por ejemplo <papel>, o en una referencia a ella.
rename-citation = { $name } es una clave de cita. Cámbiela en la biblioteca o en el archivo de bibliografía.
corrections-title = Próxima edición
corrections-add = Añadir una corrección
corrections-empty = Añada un error que encuentre en el libro impreso. Se queda aquí hasta la próxima edición.
corrections-for-reprint = Para una reimpresión
corrections-for-new-edition = Para una nueva edición
corrections-reprint = Reimpresión
corrections-new-edition = Nueva edición
corrections-to-reprint = Mover a la reimpresión
corrections-to-new-edition = Mover a la nueva edición
corrections-page = p. { $page }
corrections-page-label = Página
corrections-words-label = Palabras en el libro
corrections-text-label = Corrección
corrections-save = Añadir
corrections-save-change = Guardar
corrections-cancel = Cancelar
corrections-edit = Editar
corrections-delete = Eliminar
corrections-done = Marcar como corregida
corrections-not-done = Marcar como no corregida
corrections-hide-done = Ocultar las corregidas
corrections-added = { $name }, { $day }
corrections-wrong = La línea { $line } de next-edition.toml no es correcta, así que la lista no se puede mostrar.
corrections-open-file = Abrir el archivo
corrections-copied = El comentario está ahora en la lista para la próxima edición.
corrections-needs-project = Abra primero un proyecto. La lista para la próxima edición es un archivo del proyecto.

errata-open = Fe de erratas
errata-title = Fe de erratas
errata-of-book = Fe de erratas: { $book }
errata-words = En el libro
errata-language = es
errata-line = { $place ->
    [page] Página { $page }: { $text }
    [words] “{ $words }”: { $text }
   *[both] Página { $page }, “{ $words }”: { $text }
}
errata-copy = Copiar
errata-save = Guardar PDF…
errata-close = Cerrar
errata-saved = La fe de erratas está en { $file }.
errata-failed = Presswork no puede guardar la fe de erratas: { $reason }

index-title = Índice analítico
index-toggle = Índice analítico
menu-index = Marcar para el índice analítico
index-mark = Marcar las palabras seleccionadas
index-print = Poner el índice al final del documento
index-empty = Seleccione palabras del texto y márquelas para el índice analítico. Presswork pone una marca en el código y el índice muestra la página.
index-see = véase { $terms }
index-rename = Cambiar el nombre del término
index-needs-project = Abra primero un proyecto. El índice analítico es un archivo del proyecto.
index-needs-words = Seleccione primero las palabras para el índice.
index-file-taken = El proyecto ya tiene otro archivo con el nombre index.typ. Cambie el nombre de ese archivo y vuelva a marcar las palabras.
index-needs-engine = El índice analítico solo está disponible con el motor de Typst integrado.
outline-title = Estructura
outline-toggle = Estructura
outline-empty = El documento no tiene títulos ni figuras.
outline-errors = La estructura aparece cuando el documento no tiene errores.
outline-needs-engine = La estructura solo está disponible con el motor de Typst integrado.
outline-figure = Figura
outline-table = Tabla
outline-listing = Listado
outline-equation = Ecuación

proofs-title = Enlaces a las pruebas
proofs-title-of = Enlaces a las pruebas de { $project }
proofs-note = Un enlace a las pruebas muestra las páginas compuestas en un navegador web. Quien las lee no necesita Presswork ni una cuenta, y puede comentar cada página.
proofs-name = Nombre de la prueba
proofs-open-for = Abierto durante
proofs-days = { $count } días
proofs-make = Crear enlace
proofs-sending = Presswork está enviando las páginas al servidor.
proofs-no-pages = El documento tiene errores. Corríjalos y vuelva a crear el enlace.
proofs-render-failed = No se pudieron crear las imágenes de las páginas. Vuelva a crear el enlace.
proofs-old-server = Este servidor no puede crear enlaces a las pruebas. Actualice el servidor a la versión más reciente.
proofs-link-ready = El enlace está listo. Cópielo ahora, porque Presswork no volverá a mostrarlo. Cualquier persona que tenga el enlace puede leer las páginas.
proofs-copy = Copiar el enlace
proofs-empty = Este proyecto no tiene enlaces a las pruebas.
proofs-open = { $person } · { $pages ->
    [one] { $pages } página
   *[other] { $pages } páginas
} · Abierto hasta el { $date }
proofs-closed = { $person } · { $pages ->
    [one] { $pages } página
   *[other] { $pages } páginas
} · Cerrado
proofs-comments = { $count ->
    [one] { $count } comentario
   *[other] { $count } comentarios
}
proofs-close = Cerrar el enlace
proofs-close-confirm = Cerrar el enlace y eliminar sus páginas
proofs-page = Página { $page }

readiness-title = Antes de publicar
readiness-none = Las comprobaciones no encontraron problemas.
readiness-errors = { $count ->
    [one] 1 error impide la exportación
   *[other] { $count } errores impiden la exportación
}
readiness-print = { $count ->
    [one] 1 problema para los perfiles de exportación
   *[other] { $count } problemas para los perfiles de exportación
}
readiness-more = { $count ->
    [one] 1 problema más
   *[other] { $count } problemas más
}
readiness-fewer = Mostrar menos problemas
readiness-all-pages = Todas las páginas
readiness-pages = { $count ->
    [one] 1 página
   *[other] { $count } páginas
}
readiness-layout = { $count ->
    [one] 1 problema de composición
   *[other] { $count } problemas de composición
}
readiness-words = { $count ->
    [one] 1 punto por revisar en ortografía y manual de estilo
   *[other] { $count } puntos por revisar en ortografía y manual de estilo
}
readiness-source = { $count ->
    [one] 1 problema en el código de Typst
   *[other] { $count } problemas en el código de Typst
}
readiness-tests = { $count ->
    [one] 1 prueba de Python fallida
   *[other] { $count } pruebas de Python fallidas
}
readiness-quotations = { $count ->
    [one] 1 cita textual no coincide con su fuente
   *[other] { $count } citas textuales no coinciden con sus fuentes
}
readiness-tickets = { $count ->
    [one] 1 ticket abierto
   *[other] { $count } tickets abiertos
}
readiness-isbn = El libro tiene cubierta, pero no ISBN
readiness-cover = El libro tiene ISBN, pero no cubierta

price-title = Precio de un ejemplar
price-paperback = Tapa blanda
price-hardcover = Tapa dura
price-black = Blanco y negro
price-standard-color = Color estándar
price-premium-color = Color prémium
price-us-dollar = Dólar estadounidense
price-euro = Euro
price-pound-sterling = Libra esterlina
price-canadian-dollar = Dólar canadiense
price-australian-dollar = Dólar australiano
price-no-kind = No en este color y encuadernación
price-no-size = No en este tamaño de página
price-few-pages = { $limit } páginas o más
price-many-pages = { $limit } páginas o menos
price-no-currency = No en esta moneda
price-no-pages = Los precios necesitan las páginas del libro.
price-needs-engine = Los precios solo están disponibles con el motor de Typst integrado.
price-basis = { $pages } páginas, { $width } × { $height } mm. Sin envío ni impuestos. Tarifas del { $date }.
price-until = Hasta el { $time } puede ver el precio.
price-locked = Solo los administradores ven el precio. Usted puede solicitarlo.
price-reason = Motivo (opcional)
price-ask = Preguntar a un administrador
price-asked = Un administrador tiene su solicitud. La respuesta llega a su bandeja de entrada.
price-old-server = Solo los administradores ven el precio. Este servidor es demasiado antiguo para una solicitud.

publish-title = Exportar
publish-problems-above = { $count ->
    [one] 1 problema
   *[other] { $count } problemas
}
publish-program-note = Typst { $version } realiza la exportación de este proyecto. Con esta versión, Presswork no hace la comprobación preliminar.
publish-no-project = Abra un proyecto para exportarlo.
publish-export = Exportar
publish-exporting = Exportando…
publish-exported = { $count ->
    [one] Presswork escribió { $file } y el informe de exportación { $report }.
   *[other] Presswork escribió { $count } archivos en { $folder } y el informe de exportación { $report }.
}
publish-project-folder = la carpeta del proyecto
publish-needs-engine = Presswork no puede exportar este proyecto porque la versión de Typst que usa no está instalada. Instálela y vuelva a exportar.
publish-no-pages = El documento tiene errores. Corríjalos y vuelva a exportar.
publish-changed-pages = { $count ->
    [one] La página { $pages } cambió después de la última exportación completa.
   *[other] Las páginas { $pages } cambiaron después de la última exportación completa.
}
publish-export-changed = Exportar solo estas páginas
publish-no-changes = Ninguna página ha cambiado desde la última exportación completa.
publish-stopped = La exportación se detuvo antes de terminar. Vuelva a exportar.
publish-outside = El archivo { $path } está fuera de la carpeta del proyecto. Presswork solo escribe archivos de exportación dentro de ella.
publish-failed = No se pudo exportar el documento. { $error }
publish-write-failed = No se pudo escribir { $path }. { $error }
publish-check-offer = { $program } puede comprobar si este archivo cumple { $standards }. La descarga ocupa { $size } MB.
publish-check-download = Descargar y comprobar
publish-check-loading = Descarga de { $program }: { $percent } %
publish-check-running = { $program } está comprobando el archivo…
publish-check-agrees = { $program } { $version } comprobó el archivo, que cumple { $standards }.
publish-check-faults = { $program } { $version } comprobó el archivo, que no cumple { $standards }.
publish-check-missing = El archivo no declara que sea { $standards }.
publish-check-fault = { $count ->
    [0] { $message } ({ $rule })
    [one] Página { $pages }: { $message } ({ $rule })
   *[other] Páginas { $pages }: { $message } ({ $rule })
}
publish-check-fault-place = { $place }: { $message } ({ $rule })
publish-check-more = { $count ->
    [one] El informe de exportación contiene 1 problema más.
   *[other] El informe de exportación contiene { $count } problemas más.
}
publish-check-failed = { $program } no comprobó el archivo. { $error }
publish-check-again = Comprobar de nuevo
publish-check-epub = EPUB 3
publish-format-pdf = PDF
publish-format-png = PNG, { $ppi } ppp
publish-format-svg = SVG
publish-format-epub = EPUB
publish-add = Añadir perfil
publish-export-all = Exportar todo
publish-open = Abrir
publish-show = Mostrar en la carpeta
publish-open-failed = El sistema no abrió { $file }.
publish-cover = Cubierta…
publish-edit = Editar
publish-remove = Quitar
publish-keep = Conservar
publish-confirm-remove = Quitar { $profile }
publish-profiles-unsaved = presswork.toml tiene cambios sin guardar. Guarde el archivo en el espacio de trabajo Escribir y cambie después los perfiles.
publish-profiles-changed = Los perfiles de presswork.toml eran distintos. La lista ya los muestra. Vuelva a hacer su cambio.
publish-profiles-failed = No se pudieron guardar los perfiles. { $error }

export-form-add-title = Añadir un perfil de exportación
export-form-edit-title = Editar el perfil de exportación
export-form-cancel = Cancelar
export-form-save = Guardar
export-form-name = Nombre
export-form-name-hint = Por ejemplo, impresión o pantalla. El informe de exportación lleva este nombre.
export-form-no-name = Escriba un nombre para el perfil.
export-form-name-used = Otro perfil tiene este nombre. Escriba uno distinto.
export-form-format = Formato
export-form-format-pdf = PDF, un solo archivo
export-form-format-png = PNG, una imagen por página
export-form-format-svg = SVG, un dibujo por página
export-form-format-epub = EPUB, para lectores de libros electrónicos
export-form-main = Documento
export-form-main-hint = Por ejemplo, cover.typ. Vacío: el archivo principal.
export-form-main-problem = El documento debe estar en la carpeta del proyecto.
export-form-cover = Imagen de cubierta
export-form-cover-hint = Un archivo de imagen de la carpeta del proyecto, o cover.typ para usar la parte delantera de la cubierta impresa. Vacío: sin cubierta.
export-form-cover-problem = La imagen de cubierta debe estar en la carpeta del proyecto.
export-form-output = Archivo
export-form-output-hint = Vacío: el archivo se guarda junto al archivo principal.
export-form-output-pages-hint = {"{p}"} es el número de página. {"{0p}"} lleva ceros al principio.
export-form-output-outside = Esta ruta está fuera de la carpeta del proyecto. Escriba una ruta que esté dentro.
export-form-output-name = Este nombre de archivo no es correcto. No use < > : " | ? * y termine la ruta con un nombre.
export-form-output-extension = El nombre del archivo debe terminar en .{ $extension }.
export-form-output-shared = El perfil { $profile } también escribe este archivo. Cada exportación sustituye el archivo del otro perfil.
export-form-ppi = Resolución
export-form-ppi-hint = En píxeles por pulgada. Lo habitual: 144 para pantalla y 300 para impresión.
export-form-ppi-problem = Escriba un número entero del 1 al 65535.
export-form-printer = Norma de impresión
export-form-printer-on = Archivo para imprenta (PDF/X-4)
export-form-printer-hint = Use esta opción si la imprenta pide PDF/X. El archivo no tiene enlaces.
export-form-icc = Perfil ICC
export-form-icc-hint = Pida este archivo a la imprenta y póngalo en la carpeta del proyecto.
export-form-icc-missing = PDF/X-4 necesita el perfil ICC de la imprenta.
export-form-icc-problem = El perfil ICC debe estar en la carpeta del proyecto.
export-form-archive = Norma de archivado
export-form-archive-none = Sin norma de archivado
export-form-archive-hint = Los archivos PDF/A se pueden leer durante mucho tiempo. PDF/A-2b es la opción habitual si la imprenta o la biblioteca pide PDF/A.
export-form-accessible = Accesibilidad
export-form-accessible-on = Archivo para lectores de pantalla (PDF/UA-1)
export-form-accessible-hint = Cada imagen debe tener un texto alternativo.
export-form-version = Versión de PDF
export-form-version-any = Automática
export-form-standards-problem = Estas normas de PDF son incompatibles entre sí. Seleccione otra norma u otra versión de PDF.
export-form-standards-dropped = Presswork no conoce estas normas de PDF: { $standards }. Al guardar, se quitan.
export-form-checks = Comprobaciones previas
export-form-checks-hint = Presswork muestra una advertencia por cada página, imagen o color que no coincida. Un campo vacío no comprueba nada.
export-form-page-size = Tamaño de corte
export-form-page-size-hint = Después del corte, por ejemplo 148mm x 210mm o 6in x 9in.
export-form-bleed = Sangrado
export-form-bleed-hint = El sangrado mínimo en cada lado de cada página. Vacío: sin comprobación.
export-form-safe-margin = Margen de seguridad
export-form-safe-margin-hint = La distancia mínima entre el texto y el borde. Vacío: sin comprobación.
export-form-ink = Límite de tinta
export-form-ink-hint = En porcentaje. Muchas imprentas admiten 240. Vacío: sin comprobación.
export-form-ink-problem = Escriba un número entre 100 y 400.
export-form-bleed-problem = Use 3mm o 0.125in.
export-form-page-size-problem = Use 148mm x 210mm.
export-form-image-ppi = Resolución mín. de imagen
export-form-image-ppi-hint = En píxeles por pulgada. Las imprentas suelen pedir 300.
export-form-colors = Colores permitidos
export-form-colors-any = Todos los colores
export-form-colors-cmyk = CMYK, gris y tintas planas
export-form-colors-gray = Solo gris
typeset-title = Control de composición
typeset-empty = Presswork no encontró problemas de composición.
typeset-needs-engine = El informe de composición solo está disponible con el motor de Typst integrado.
typeset-margins = Texto en los márgenes
typeset-widows = Líneas viudas
typeset-orphans = Líneas huérfanas
typeset-short-lines = Últimas líneas cortas
typeset-hyphens = Guiones consecutivos
typeset-loose-lines = Espacios muy anchos
typeset-grid = Líneas fuera de la cuadrícula base
typeset-other = Otros problemas
typeset-page = Página { $page }
typeset-measure-page = { $measure } · página { $page }
typeset-characters = { $count ->
    [one] 1 carácter
   *[other] { $count } caracteres
}
typeset-lines = { $count } líneas
typeset-show = Mostrar en la página
typeset-source = Mostrar el código en el espacio de trabajo Escribir
typeset-repair = Probar otros interletrados en este párrafo
typeset-room-after-italics = Añadir espacio después de las letras cursivas
typeset-setting-error = No se pudo guardar el ajuste. { $error }
repair-starts = Presswork está preparando las versiones…
repair-tries = Presswork está probando la versión { $number } de { $count }…
repair-before = Como está ahora
repair-normal = Interletrado normal
repair-change = Interletrado { $change }
repair-pages = { $count ->
    [one] Solo cambia la página { $page }
   *[other] Cambian { $count } páginas a partir de la { $page }
}
repair-none = Ningún interletrado entre −1 % y +1 % corrige este párrafo sin crear un problema nuevo. Cambie algunas palabras.
repair-no-source = El texto de este párrafo procede de código, así que Presswork no puede cambiarlo.
repair-use = Usar esta versión
repair-cancel = Cancelar
repair-close = Cerrar
picture-text-changed = El texto de la imagen cambió, así que la imagen conserva su tamaño. Inténtelo de nuevo.
repair-text-changed = El texto cambió, así que Presswork no aplicó el nuevo interletrado. Inténtelo de nuevo.
typeset-count = { $count ->
    [one] 1 problema de composición
   *[other] { $count } problemas de composición
}

problem-on-page = Página { $page }: { $problem }
problem-in-profile = Perfil de exportación “{ $profile }”: { $problem }
problem-resolution = La imagen tiene { $ppi } ppp. El perfil exige { $minimum } ppp.
problem-alt = La imagen no tiene texto alternativo.
problem-heading-level = Un título de nivel { $level } sigue a un título de nivel { $previous }. Los lectores de pantalla usan los niveles para desplazarse por el documento.
problem-pdf-image = Esta imagen es un archivo PDF, y un archivo PDF/X-4 no puede contenerla. Conviértala en un archivo SVG.
problem-epub = El archivo EPUB no incluye este elemento: { $element }. Póngalo dentro de html.frame() para añadirlo como imagen.
problem-table-header = La tabla no tiene fila de encabezado. Añada table.header() con los nombres de las columnas.
problem-font = La familia tipográfica { $family } no está disponible. Typst usa otra tipografía.
problem-glyphs = Ninguna tipografía tiene estos caracteres: { $characters }
problem-page-size = La página mide { $width } × { $height } { $unit }. El perfil exige { $needed_width } × { $needed_height } { $unit }.
problem-color = El documento usa el color { $color }. El perfil solo permite { $permitted }.
problem-gradient = Un degradado usa el espacio de color { $space }. El perfil solo permite { $permitted }.
problem-bleed = La página tiene un sangrado de { $bleed } { $unit }. El perfil exige { $needed }.
problem-near-edge = El texto está a { $distance } { $unit } del borde de la página. El perfil exige { $needed }.
problem-ink = El color tiene un { $percent } % de tinta. El perfil permite un { $maximum } %.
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
colors-cmyk = CMYK, gris y tintas planas
colors-gray = colores grises

proofreading-spelling = La palabra “{ $word }” no está en el diccionario ({ $language }).
proofreading-style = El manual de estilo no permite “{ $text }”.
proofreading-shared-rule = Esta regla es de la organización.
proofreading-replacement = Presione { $shortcut } para cambiar el texto a “{ $replacement }”.
proofreading-suggestions = Presione { $shortcut } para mostrar las correcciones.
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
source-correct-heading-without-space = Convertir la línea en título
source-correct-space-before-footnote = Quitar el espacio
source-correct-lost-character = Mostrar el signo
source-correct-lost-label = Mostrar el texto
source-correct-comment-in-text = Mostrar el texto
source-correct-accidental-list = Mantener la línea en el párrafo
source-correct-quotes-in-string = Usar corchetes
source-correct-apostrophe-at-start = Usar un apóstrofo
source-correct-space-from-function = Quitar el salto de línea
source-correct-repeated-supplement = Quitar la palabra
source-correct-typed-reference = Usar una referencia
source-correct-typed-heading-number = Quitar el número escrito
source-correct-hyphen-as-dash = Usar una semirraya
source-correct-space-before-unit = Mantener juntos el número y la unidad
source-ignore = Desactivar esta comprobación en el proyecto
source-ignore-detail = Presswork añade la comprobación a la lista ignore de presswork.toml.
source-ignore-error = No se pudo modificar presswork.toml. { $error }
source-ignore-unsaved = presswork.toml tiene cambios sin guardar. Guarde el archivo y desactive después la comprobación.
proofreading-no-corrections = Presswork no tiene correcciones para el texto en el que está el cursor.

data-unknown-key = Presswork no conoce la clave “{ $name }”.
data-unknown-key-similar = Presswork no conoce la clave “{ $name }”. La clave “{ $similar }” es parecida.
habit-unit = Python no tiene unidades. Escriba { $text }.
habit-argument = En Python, este argumento se escribe { $text }.
habit-value = En Python, este valor se escribe { $text }.
habit-dictionary = En Python, los nombres van entre comillas y el conjunto entre { "{ }" }.
habit-content = Python no admite texto entre corchetes. Escriba el texto entre comillas, como primer argumento.
habit-let = Python no tiene “let”. Escriba solo el nombre.
habit-comment = En Python, un comentario empieza con #.
habit-block = En Python, un bloque no va entre { "{ }" }. Termine la línea con dos puntos y sangre las líneas siguientes.
python-import = Importar { $name }

key-project = El nombre y el archivo principal del proyecto.
key-project-name = El nombre del proyecto. Esta clave es obligatoria.
key-project-main = La ruta del archivo principal de Typst. El valor predeterminado es main.typ.
key-project-typst = La versión de Typst que necesita el proyecto.
key-project-typst-corrections = false selecciona las páginas del Typst oficial. El valor predeterminado es true.
key-export = Un perfil de exportación.
key-export-name = El nombre del perfil. Esta clave es obligatoria.
key-export-format = El formato del archivo. El valor predeterminado es pdf.
key-export-main = Otro archivo de Typst del proyecto, por ejemplo cover.typ.
key-export-output = La ruta del archivo en la carpeta del proyecto. En los archivos PNG y SVG, {"{"}p{"}"} es el número de página.
key-export-standards = Las normas de PDF del archivo.
key-export-cover = La imagen de cubierta de un libro electrónico.
key-export-icc-profile = El perfil de color de la imprenta. La norma x-4 lo necesita.
key-export-ppi = La resolución de los archivos PNG. El valor predeterminado es 144.
key-export-image-ppi = La comprobación previa a la exportación señala las imágenes con una resolución menor.
key-export-page-size = La comprobación previa a la exportación señala las páginas con otro tamaño, por ejemplo 6in x 9in.
key-export-colors = La comprobación previa a la exportación señala otros colores. cmyk también permite el gris y las tintas planas.
key-export-bleed = La comprobación previa a la exportación señala las páginas con menos sangrado, por ejemplo 3mm.
key-export-safe-margin = La comprobación previa a la exportación señala el texto que está más cerca del borde de la página.
key-export-max-ink = La comprobación previa a la exportación señala los colores con más tinta, en porcentaje.
key-publication = Los datos del libro para las tiendas y los lectores de libros electrónicos.
key-publication-publisher = El nombre de la editorial.
key-publication-isbn = El ISBN del libro impreso, con 13 cifras.
key-publication-ebook-isbn = El ISBN del libro electrónico, con 13 cifras.
key-publication-published = La fecha de publicación: un año, un mes o un día, por ejemplo 2027-03-01.
key-publication-subjects = Las materias del libro.
key-publication-description = El texto sobre el libro para las tiendas.
key-publication-rights = La línea de derechos de autor del libro.
key-publication-subtitle = El subtítulo del libro.
key-publication-thema = Los códigos Thema del libro, para las tiendas de la mayoría de los países.
key-publication-bisac = Los códigos BISAC del libro, para las tiendas de Estados Unidos y Canadá.
key-publication-prices = Los precios del libro impreso, cada uno con un código de moneda, por ejemplo 24.00 EUR.
key-publication-ebook-prices = Los precios del libro electrónico, cada uno con un código de moneda.
key-publication-contributor = Una persona que participa en el libro. Sin esta tabla, las personas son los autores del documento.
key-publication-contributor-name = El nombre de la persona.
key-publication-contributor-role = La función de la persona en el libro. Sin función, la persona es autora.
key-publication-binding = La encuadernación del libro impreso. El precio de un ejemplar depende de ella.
key-publication-ink = La tinta de las páginas. El precio de un ejemplar depende de ella.
key-publication-currency = La moneda del precio de un ejemplar.
key-pages = Los ajustes del aspecto de las páginas.
key-pages-room-after-italics = true añade espacio después de una letra cursiva que se inclina sobre el carácter siguiente.
key-typeset = Los límites del informe de composición.
key-typeset-baseline-grid = La distancia entre dos líneas de la cuadrícula, por ejemplo 13pt. Activa la comprobación de la cuadrícula.
key-typeset-baseline-start = La distancia de la primera línea de la cuadrícula al borde superior de la página o al margen.
key-typeset-baseline-from = El borde desde el que empieza la cuadrícula. El valor predeterminado es page.
key-typeset-margins = Indica si el informe muestra el texto en los márgenes. El valor predeterminado es true.
key-typeset-widows = Indica si el informe muestra la última línea de un párrafo sola al principio de una página. El valor predeterminado es true.
key-typeset-orphans = Indica si el informe muestra la primera línea de un párrafo sola al final de una página. El valor predeterminado es true.
key-typeset-stacked-hyphens = El número máximo de líneas consecutivas terminadas en guion. El valor predeterminado es 3.
key-typeset-short-last-line = El número mínimo de caracteres en la última línea de un párrafo. El valor predeterminado es 5.
key-typeset-loose-spacing = El espacio máximo entre palabras, en porcentaje de su ancho normal. El valor predeterminado es 150.
key-source = Los ajustes de las comprobaciones del código de Typst.
key-source-ignore = Las comprobaciones que el proyecto no usa.
key-source-use = Las comprobaciones que están desactivadas si no figuran en esta lista.

key-rule = Una regla del manual de estilo.
key-rule-text = Las palabras que busca la regla. Las letras minúsculas también encuentran mayúsculas.
key-rule-pattern = La expresión regular con la que busca la regla.
key-rule-replacement = El texto que sustituye a las palabras. $1 es el primer grupo del patrón.
key-rule-message = El texto que Presswork muestra en las palabras encontradas.

key-work = Una obra. Su texto la cita con este nombre.
key-work-type = El tipo de obra.
key-work-title = El título.
key-work-author = Los autores, por ejemplo “Hamilton, Linda”.
key-work-date = La fecha de publicación: un año, un mes o un día, por ejemplo 2021-03-01.
key-work-parent = La obra que contiene esta, por ejemplo la revista de un artículo.
key-work-publisher = La editorial.
key-work-editor = Los editores.
key-work-affiliated = Otras personas, con su función.
key-work-edition = La edición.
key-work-volume = El número del volumen.
key-work-volume-total = El número total de volúmenes.
key-work-issue = El número del fascículo.
key-work-chapter = El número del capítulo. Un capítulo con título es una obra de tipo chapter.
key-work-page-range = Las páginas de la obra dentro de la que la contiene, por ejemplo 812-847.
key-work-page-total = El número total de páginas.
key-work-serial-number = Un número de la obra, por ejemplo su DOI o su ISBN.
key-work-url = La dirección web de la obra.
key-work-language = El código del idioma de la obra, por ejemplo en o de-CH.
key-work-genre = La clase de obra, por ejemplo “Tesis doctoral”.
key-work-organization = La organización para la que los autores hicieron la obra.
key-work-location = El lugar de la obra o del evento.
key-work-archive = El archivo o la colección que conserva la obra.
key-work-archive-location = El lugar del archivo.
key-work-call-number = La signatura de la obra en el archivo.
key-work-time-range = El tiempo de la parte dentro de una grabación, por ejemplo 00:57-06:21.
key-work-runtime = La duración de la grabación, por ejemplo 01:42:21.
key-work-note = Un texto al final de la entrada en la bibliografía.
key-work-abstract = El resumen.
key-person-name = El apellido.
key-person-given-name = El nombre de pila.
key-person-prefix = Las palabras que van antes del apellido, por ejemplo von.
key-person-suffix = Las palabras que van después del nombre, por ejemplo Jr.
key-person-comma-suffix = Indica si hay una coma antes del sufijo.
key-person-alias = Otro nombre de la persona, por ejemplo un nombre de usuario.
key-role = Lo que hicieron las personas.
key-role-names = Las personas.
key-publisher-name = El nombre de la editorial.
key-publisher-location = La ciudad de la editorial.
key-url-value = La dirección.
key-url-date = El día en que leyó la página.
key-serial-doi = El Digital Object Identifier.
key-serial-isbn = El número del libro.
key-serial-issn = El número de la revista.
key-serial-pmid = El número en PubMed.
key-serial-pmcid = El número en PubMed Central.
key-serial-arxiv = El número en arXiv.
key-serial-serial = Un número de otro tipo.
key-serial-other = Un número de otro tipo.
proofreading-add-word = Añadir “{ $word }” a la lista de palabras
proofreading-add-word-detail = Presswork añade la palabra al archivo presswork-words.txt de la carpeta del proyecto.
proofreading-add-word-error = No se pudo escribir presswork-words.txt. { $error }
proofreading-add-personal = Añadir “{ $word }” al diccionario personal
proofreading-add-personal-detail = Presswork añade la palabra a su diccionario personal. A partir de entonces es correcta en todos sus proyectos.
proofreading-add-personal-error = No se pudo escribir en su diccionario personal. { $error }
proofreading-personal-unavailable = Presswork no tiene una carpeta para su diccionario personal en este equipo.
proofreading-personal-error = No se pudo crear su diccionario personal. { $error }
proofreading-personal-open-error = No se pudo abrir su diccionario personal. Abra { $path } en un editor de texto.
style-error-file = El archivo del manual de estilo { $file } no es válido. { $problem }
style-error-missing = La regla { $rule } de { $file } no tiene texto ni patrón.
style-error-both = La regla { $rule } de { $file } tiene un texto y un patrón. Use solo uno de los dos.
style-error-empty = La regla { $rule } de { $file } tiene un texto o un patrón vacío.
style-error-pattern = El patrón de la regla { $rule } de { $file } no es válido: { $problem }.

logs-toggle = Registro
logs-errors = { $count ->
    [one] 1 error en el registro
   *[other] { $count } errores en el registro
}
logs-warnings = { $count ->
    [one] 1 advertencia en el registro
   *[other] { $count } advertencias en el registro
}
logs-title = Registro
logs-tab-all = Todo
logs-tab-warnings = Advertencias
logs-tab-errors = Errores
logs-copy = Copiar estas entradas
logs-copy-output = Copiar la salida
logs-column-time = Hora
logs-column-level = Nivel
logs-column-area = Área
logs-column-message = Mensaje
logs-find = Buscar en el registro
logs-empty = Ninguna entrada del registro coincide con el filtro.

status-typst = Typst { $version }
status-typst-official = Typst { $version }, páginas oficiales
status-typst-missing = Typst { $pin } no está instalado
status-typst-invalid = Versión fijada de Typst no válida

toolchains-title = Versiones de Typst y diccionarios
toolchains-installed = Instaladas
toolchains-available = Disponibles en GitHub
toolchains-built-in = Con correcciones
toolchains-built-in-official = Páginas oficiales
toolchains-use = Usar en este proyecto
toolchains-remove = Quitar
toolchains-checkers = Validadores de archivos exportados
toolchains-python = Python
toolchains-checker-error = No se pudo quitar { $program }. { $error }
toolchains-install = Instalar
toolchains-installing = Instalando: { $percent } %
toolchains-load-error = No se pudo obtener la lista de versiones. { $error }
toolchains-retry = Reintentar
toolchains-all-installed = Todas las versiones disponibles están instaladas.
toolchains-size = { $megabytes } MB
toolchains-project-none = Abra un proyecto para seleccionar su versión de Typst.
toolchains-project-built-in = Este proyecto usa el Typst { $version } integrado, con las correcciones de Presswork para las notas al pie y las tablas divididas.
toolchains-project-official = Este proyecto usa el Typst { $version } integrado. Sus páginas son iguales que las del Typst oficial.
toolchains-project-managed = Este proyecto usa Typst { $version } para la vista previa. Las exportaciones, el autocompletado y otras ayudas del editor necesitan el Typst { $embedded } integrado.
toolchains-project-missing = Este proyecto tiene fijada la versión { $pin } de Typst. Instale una que coincida.
toolchains-project-invalid = La versión de Typst fijada en presswork.toml, “{ $pin }”, no es válida.
toolchains-install-error = No se instaló Typst { $version }. { $error }
toolchains-remove-error = No se quitó Typst { $version }. { $error }
toolchains-pin-error = No se pudo fijar la versión. { $error }
toolchains-no-folder = No se encontró una carpeta para las versiones de Typst.

dictionaries-title = Diccionarios
dictionaries-install = Descargar
dictionaries-remove = Quitar
dictionaries-install-error = No se pudo descargar el diccionario de { $language }. { $error }
dictionaries-remove-error = No se pudo quitar el diccionario de { $language }. { $error }
dictionary-en-US = inglés (Estados Unidos)
dictionary-en-GB = inglés (Reino Unido)
dictionary-de-DE = alemán (Alemania)
dictionary-de-AT = alemán (Austria)
dictionary-de-CH = alemán (Suiza)
dictionary-fr-FR = francés (Francia)
dictionary-es-ES = español (España)
dictionary-it-IT = italiano (Italia)
dictionary-nl-NL = neerlandés (Países Bajos)
dictionary-pt-BR = portugués (Brasil)
dictionary-pt-PT = portugués (Portugal)
dictionary-pl-PL = polaco (Polonia)
dictionary-ru-RU = ruso (Rusia)
dictionary-da-DK = danés (Dinamarca)
search-toggle = Buscar en el proyecto
search-title = Buscar en el proyecto
search-placeholder = Buscar en todos los archivos
search-replace-all = Reemplazar todo
search-replace-count = { $count ->
    [one] Reemplazar 1 resultado
   *[other] Reemplazar { $count } resultados
}
search-delete-count = { $count ->
    [one] Eliminar 1 resultado
   *[other] Eliminar { $count } resultados
}
search-count = { $total ->
    [one] 1 resultado
   *[other] { $total } resultados
} en { $files ->
    [one] 1 archivo
   *[other] { $files } archivos
}
search-more = La lista muestra solo los primeros resultados. El botón los cambia todos.
search-replaced = Presswork reemplazó { $total ->
    [one] 1 resultado
   *[other] { $total } resultados
} en { $files }. Puede deshacer el cambio en cada archivo.
search-deleted = Presswork eliminó { $total ->
    [one] 1 resultado
   *[other] { $total } resultados
} en { $files }. Puede deshacer el cambio en cada archivo.
file-list-more = { $files } y { $count ->
    [one] 1 archivo más
   *[other] { $count } archivos más
}

preview-comment = Comentar en la página
preview-comment-picture = Imagen
preview-comment-no-text = Esta página no tiene texto ni imágenes de sus archivos.

search-everywhere = Buscar en todo
search-everywhere-tip = Buscar en todo (Shift dos veces o { $shortcut })
search-everywhere-placeholder = Escriba el nombre de un archivo, un título, un comando o un proyecto
search-files = Archivos
search-structure = Estructura
search-page = Página { $page }
search-commands = Comandos
search-projects = Proyectos recientes
search-wiki-pages = Wiki
search-wiki-texts = En el texto de la wiki
search-nothing = Sin resultados
search-line = Ir a la línea { $line }
search-line-hint = Escriba el número de una línea.
search-workspace = Espacio de trabajo
tab-close = Cerrar la pestaña
tab-menu-close = Cerrar
tab-menu-close-others = Cerrar las demás
text-menu-cut = Cortar
text-menu-copy = Copiar
text-menu-paste = Pegar
text-menu-select-all = Seleccionar todo
text-menu-comment = Comentar las líneas
text-menu-definition = Ir a la definición
text-menu-index = Marcar para el índice
text-menu-ticket = Nuevo ticket
text-menu-correction = Añadir a la próxima edición
right-click-open = Abrir
right-click-go = Ir a este lugar
right-click-copy = Copiar el texto
right-click-copy-path = Copiar la ruta
right-click-show-folder = Mostrar en la carpeta
search-recent-files = Archivos recientes
search-recent-placeholder = Escriba el nombre de un archivo reciente
books-title = Libros
books-tab = Libros
books-empty = La organización aún no tiene proyectos.
books-old-server = Este servidor no guarda las etapas de los libros. Actualice el servidor.
books-details = Detalles
books-stage = Etapa
books-open = Abrir el proyecto
books-copy-name = Copiar el nombre
wiki-tab = Wiki
wiki-pages = Páginas
wiki-empty = La wiki no tiene páginas.
wiki-old-server = Este servidor no tiene una wiki. Actualice el servidor.
wiki-new = Página nueva
wiki-new-below = Página nueva debajo
wiki-name = Título
wiki-rename = Cambiar el título
wiki-move = Mover…
wiki-move-title = Mover “{ $name }”
wiki-move-below = Debajo de
wiki-move-top = Ninguna página, al principio
wiki-move-confirm = Mover
wiki-move-cancel = Cancelar
wiki-edit = Editar
wiki-done = Listo
wiki-back = Páginas
wiki-history = Historial
wiki-restore = Restaurar este texto
wiki-changed = { $person ->
    [none] Cambios: { $date }
   *[other] Cambios de { $person }, { $date }
}
wiki-mentioned-in = Mencionado en
wiki-problem = El texto tiene un error: { $message }
wiki-copy-name = Copiar el título
wiki-copy-text = Copiar el texto
wiki-delete-title = ¿Eliminar la página “{ $name }”?
wiki-delete-body = { $below ->
    [yes] Las páginas que están debajo se conservan. Puede restaurar la página desde el archivo hasta el { $until }.
   *[no] Puede restaurar la página desde el archivo hasta el { $until }.
}
stage-manuscript = Manuscrito
stage-editing = Edición
stage-typesetting = Composición
stage-proofs = Pruebas
stage-printing = En imprenta
stage-published = Publicado
notifications-title = Notificaciones
notifications-toggle = Notificaciones
notifications-empty = Aún no hay notificaciones.
notifications-clear = Borrar

tests-title = Pruebas de Python
menu-tests = Pruebas de Python
tests-empty = Las pruebas de Python miden las páginas del proyecto, por ejemplo la posición de una línea o la página de un título. Presswork le escribe las primeras pruebas.
tests-set-up = Preparar las pruebas
tests-size = La preparación descarga uv, Python y pytest: { $size } MB.
tests-trust = Las pruebas de este proyecto son programas. Pueden leer los archivos del proyecto, pero no el resto de sus archivos, y no pueden modificar ningún archivo ni usar la red. Ejecútelas solo si confía en el proyecto.
tests-run = Ejecutar las pruebas
tests-stop = Detener las pruebas
tests-running = Ejecutando las pruebas…
tests-running-one = { $number } de { $count }: { $name }
tests-line = Línea { $line }: { $message }
tests-other-line = { $file }, línea { $line }: { $message }
tests-moved = { $count ->
    [one] Cambió 1 medida
   *[other] Cambiaron { $count } medidas
}
tests-stopped = Las pruebas se detuvieron antes de terminar.
tests-output = Mostrar la salida
tests-open = Abrir la prueba
tests-loading = Descarga de uv: { $percent } %
tests-passed = { $count ->
    [one] 1 prueba superada.
   *[other] { $count } pruebas superadas.
}
tests-failed = Pruebas fallidas: { $failed } de { $count }.
tests-none = Presswork no encontró pruebas en la carpeta “tests”.
tests-save = Guardar las medidas nuevas
tests-error = Las pruebas no se ejecutaron.
tests-before-export = Ejecutar las pruebas antes de cada exportación
tests-setting-error = No se pudo guardar el ajuste. { $error }
tests-needs-project = Abra primero un proyecto. Las pruebas de Python son archivos de la carpeta de un proyecto.
tests-wait = Los textos del proyecto aún están llegando del servidor. Vuelva a ejecutar las pruebas cuando hayan llegado.
tests-no-program = Presswork no tiene Python para este equipo.
tests-export-waits = Las pruebas de Python se ejecutan antes de la exportación…
tests-export-stopped = Pruebas de Python fallidas: { $failed } de { $count }. Por eso Presswork no exportó los archivos.
tests-export-error = Las pruebas de Python no se ejecutaron, así que Presswork no exportó los archivos.
tests-show = Mostrar las pruebas
tests-export-anyway = Exportar sin las pruebas
tests-page = La página que midió la prueba
tests-show-page = Mostrar la página medida
tests-add = Añadir una prueba
tests-add-words = Elija una prueba. Presswork la escribe en su archivo de pruebas, y usted cambia las palabras y los números.
test-example-the-chapter-starts-on-a-right-hand-page = Un capítulo empieza en página derecha
test-example-the-heading-is-on-its-page = Un título está en su página
test-example-the-table-stays-on-one-page = Una tabla cabe en una sola página
test-example-the-figure-is-on-its-page = Una figura está en su página
test-example-the-headings-have-the-same-space-above = Los títulos tienen el mismo espacio por encima
test-example-no-line-goes-into-the-margin = Ninguna línea invade el margen
test-example-the-text-has-one-font = El texto tiene una sola fuente
test-example-the-pages-fill-complete-sheets = Las páginas completan los pliegos
test-example-a-quotation-has-an-indent = Una cita tiene sangría
test-example-the-text-has-its-font = El texto tiene su fuente
test-example-the-page-has-its-width = La página tiene su ancho
test-example-the-heading-has-its-space = Un título tiene su espacio por debajo

finding-line = “{ $words }”, en la página { $page },
finding-line-only = “{ $words }”
finding-of-page = La página { $page }
finding-page-number = la página { $page }
finding-quoted = “{ $words }”
finding-next-line = la línea siguiente
finding-left = { $it } empieza a { $value } del borde izquierdo de la página.
finding-right = { $it } termina a { $value } del borde izquierdo de la página.
finding-center = { $it } tiene su centro a { $value } del borde izquierdo de la página.
finding-top = { $it } tiene su borde superior a { $value } del borde superior de la página.
finding-bottom = { $it } tiene su borde inferior a { $value } del borde superior de la página.
finding-baseline = { $it } tiene su línea base a { $value } del borde superior de la página.
finding-width = { $it } mide { $value } de ancho.
finding-height = { $it } mide { $value } de alto.
finding-indent = { $it } tiene una sangría de { $value }.
finding-space-above = { $it } tiene un espacio de { $value } por encima.
finding-size = { $it } tiene un cuerpo de letra de { $value }.
finding-font = { $it } tiene la fuente { $value }.
finding-weight = { $it } tiene el grosor de letra { $value }.
finding-style = { $it } tiene el estilo de letra { $value }.
finding-color = { $it } tiene el color { $value }.
finding-number = { $it } es la página { $value } del archivo.
finding-label = { $it } tiene el número de página { $value }.
finding-page = { $it } está en { $value }.
finding-space = { $it } y { $other } tienen un espacio de { $value } entre sí.
finding-words = { $is ->
    [yes] { $it } contiene las palabras { $wanted }.
   *[no] { $it } no contiene las palabras { $wanted }.
}
finding-is-right-hand = { $is ->
    [yes] { $it } es una página derecha.
   *[no] { $it } no es una página derecha.
}
finding-is-empty = { $is ->
    [yes] { $it } está vacía.
   *[no] { $it } no está vacía.
}
finding-is-first = { $is ->
    [yes] { $it } es la primera línea de su párrafo.
   *[no] { $it } no es la primera línea de su párrafo.
}
finding-is-last = { $is ->
    [yes] { $it } es la última línea de su párrafo.
   *[no] { $it } no es la última línea de su párrafo.
}
finding-is-hyphenated = { $is ->
    [yes] { $it } termina con un guion.
   *[no] { $it } no termina con un guion.
}
finding-value = { $it } es { $value }.
finding-wants-equal = La prueba espera { $wanted }.
finding-wants-different = La prueba espera un valor distinto.
finding-wants-more = La prueba espera más de { $wanted }.
finding-wants-at-least = La prueba espera { $wanted } o más.
finding-wants-less = La prueba espera menos de { $wanted }.
finding-wants-at-most = La prueba espera { $wanted } o menos.
finding-and-wants = { $finding } { $wish }
key-tests = Los ajustes de las pruebas de Python.
key-tests-before-export = true ejecuta las pruebas de Python antes de cada exportación. Si una prueba falla, Presswork pregunta antes de exportar.
key-packages = Los paquetes que este proyecto obtiene de repositorios de Git.
key-packages-name = Un paquete. Una importación de “@local/nombre:1.2.0” obtiene la etiqueta “v1.2.0” o “1.2.0” de su repositorio.
key-packages-git = La dirección del repositorio de Git. Empieza por https:// o ssh://.

lift-title = Extraer una tabla
lift-original = Original
lift-result = Su tabla
lift-before = Claude recibe esta imagen a través de su servidor. Una tabla suele costar menos de un centavo.
lift-before-text = Claude recibe esta imagen y su texto a través de su servidor. Una tabla suele costar menos de un centavo.
lift-read = Leer la tabla
lift-reads = Claude lee la tabla…
lift-again = Leer de nuevo con { $reader }
lift-again-cost = Cuesta unos { $cents } centavos
lift-retry = Intentar de nuevo
lift-insert = Insertar
lift-copy = Copiar el código
lift-close = Cerrar
lift-lines = Líneas como en el original
lift-cite = Citar la fuente
lift-cost = Costo: { $cents } centavos
lift-correct = Todas las palabras y los números son como en la página.
lift-no-words = Esta página no tiene texto para una comprobación. Compare cada celda con la imagen.
lift-doubts = Compare estas celdas con el original. Intro confirma una celda.
lift-place = Fila { $row }, columna { $column }
lift-caption = Compare el título y las notas con el original.
lift-missing = { $more ->
    [0] En la página, pero no en la tabla: { $words }
   *[other] En la página, pero no en la tabla: { $words }. Hay { $more } más.
}
lift-cell-correct = Esta celda es correcta
lift-no-preview = Presswork no puede mostrar esta tabla.
lift-no-table = Claude no encontró ninguna tabla en la imagen.
lift-too-long = La tabla es demasiado larga para una imagen. Dibuje un marco alrededor de una parte.
lift-refused = Claude no leyó esta imagen.
lift-over-limit = El dinero de este mes no alcanza para esta tabla. Un administrador puede cambiar el límite.
lift-busy = Claude no responde ahora. Inténtelo de nuevo en unos minutos.
lift-account = Claude no aceptó la clave del servidor, o su cuenta no tiene dinero. Hable con la persona que administra el servidor.
lift-failed = No se leyó la tabla. Inténtelo de nuevo.
lift-not-permitted = Un administrador decide quién puede usar Claude. Pídaselo, o abra un proyecto del servidor para enviar una solicitud.
lift-not-permitted-ask = Un administrador decide quién puede usar Claude. Puede solicitarlo.
lift-asked = Un administrador tiene su solicitud. La respuesta llegará a su bandeja de entrada.
lift-no-key = Este servidor no tiene ninguna clave para Claude. La persona que administra el servidor puede añadir una.
lift-off = Claude está desactivado en su organización. Un administrador puede fijar un límite para cada mes.
lift-old-server = Este servidor es demasiado antiguo para leer tablas.
lift-needs-server = Claude lee las tablas a través de un servidor. Primero inicie sesión en su servidor.

admin-section-claude = Claude
claude-no-key = Este servidor no tiene ninguna clave para Claude. La persona que administra el servidor puede añadir una.
claude-off = Claude está desactivado porque el límite es cero.
claude-old-server = Este servidor es demasiado antiguo para Claude.
claude-limit = Límite para cada mes
claude-limit-hint = En dólares estadounidenses. Claude se detiene antes de que los costos de un mes superen el límite.
claude-save = Guardar
claude-spent = Usado este mes
claude-people = Estas personas pueden usar Claude
claude-used = { $tables ->
    [one] 1 tabla, { $cents } centavos
   *[other] { $tables } tablas, { $cents } centavos
}

# The ISBNs of an organization
admin-section-isbns = ISBN
isbn-search = Número o título
isbn-taken-count = { $count } en uso
isbn-free-count = { $count } libres
isbn-add = Añadir números…
isbn-add-list = Añadir
isbn-add-note = Pegue la lista de su agencia de ISBN o las primeras cifras que son iguales en todos sus números.
isbn-found = { $count ->
    [one] 1 número
   *[other] { $number } números
}
isbn-added = { $count ->
    [one] 1 número es nuevo.
   *[other] { $number } números son nuevos.
}
isbn-known = { $count ->
    [one] 1 número ya estaba en la lista.
   *[other] { $number } números ya estaban en la lista.
}
isbn-added-and-known = { $added } { $known }
isbn-wrong = “{ $number }” no es un ISBN.
isbn-nothing = El texto no contiene ningún ISBN.
isbn-too-many = Una lista puede tener como máximo { $most } números.
isbn-none-taken = Ningún libro tiene un número.
isbn-none-free = No hay ningún número libre.
isbn-more = Mostrar más
isbn-form-print = Impreso
isbn-form-ebook = Digital
isbn-mark = Marcar como usado
isbn-mark-title = Título del libro
isbn-make-free = Liberar
isbn-make-free-note = Un ISBN solo puede pertenecer a un libro. Libere este número solo si ningún ejemplar del libro lo tiene.
isbn-remove = Eliminar
isbn-old-server = Este servidor es demasiado antiguo para una lista de ISBN.

menu-python-cover = Nueva cubierta con Python
python-cover-title = Cubierta
python-cover-build = Generar
python-cover-stop = Detener
python-cover-building = El script dibuja la cubierta…
python-cover-trust = El script de esta cubierta es un programa del proyecto. Puede leer los archivos del proyecto y escribir la cubierta, pero no puede leer el resto de sus archivos ni usar la red. Ejecútelo solo si confía en el proyecto.
python-cover-run = Ejecutar el script
python-cover-built = Presswork escribió la cubierta en { $folder }.
python-cover-failed = El script se detuvo: { $words }
python-cover-not-built = La cubierta no está generada.
python-cover-not-recorded = Estos archivos no están registrados. Registre la cubierta que va a la imprenta.
python-cover-recorded = Los archivos son los registrados.
python-cover-record = Registrar
python-cover-pages = Páginas en el registro: { $recorded }. Páginas del libro: { $now }. Genere la cubierta de nuevo.
python-cover-trim = El tamaño de página del libro cambió después del registro. Genere la cubierta de nuevo.
python-cover-file = { $file } no es el archivo registrado.
python-cover-needs-pages = Presswork debe componer el libro antes de generar la cubierta.
python-cover-there = Este proyecto ya tiene un script para la cubierta.
python-cover-record-failed = Presswork no escribió el registro: { $error }
shop-data-title = Datos para las tiendas
shop-data-format = ONIX 3.0
shop-data-written = Presswork escribió { $file }.
shop-data-missing = Los datos para las tiendas necesitan { $details }. Complete los datos del libro.
shop-data-gap-isbn = un ISBN
shop-data-gap-title = un título
shop-data-gap-publisher = la editorial
shop-data-gap-published = la fecha de publicación
shop-data-no-pages = El documento tiene errores. Corríjalos y exporte de nuevo.
readiness-python-cover = La cubierta no es la registrada
