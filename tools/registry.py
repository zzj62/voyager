"""Generate Inno Setup registry entries from the portable registration script."""
import re
from pathlib import Path

script = Path('dist/Instalar.ps1').read_text('utf-8-sig')
def field(name):
    return re.search(r"^\$" + name + "='([^']+)'", script, re.M)[1]

classes = field('classes') + chr(92)
caps = field('caps')
app = classes + r'Applications\voyager.exe'
items = []
def add(key, name, value, flags='uninsdeletevalue'):
    value = value.replace('"', '""')
    items.append(f'Root: HKCU; Subkey: "{{#Prefix}}{key}"; ValueType: string; ValueName: "{name}"; ValueData: "{value}"; Flags: {flags}')

exe = r'"{app}\voyager.exe"'
icon = exe + ',0'
add(field('apps'), 'voyager', caps)
add(caps, 'ApplicationName', 'voyager', 'uninsdeletekey')
add(caps, 'ApplicationDescription', 'Visor de imágenes, vídeos y PDF')
add(caps, 'ApplicationIcon', icon)
groups = [(field('imageId'), 'Imagen', field('images').split()),
          (field('videoId'), 'Vídeo', field('videos').split()),
          (field('pdfId'), 'Documento PDF', ['.pdf'])]
for prog, label, extensions in groups:
    add(classes + prog, '', label, 'uninsdeletekey')
    for ext in extensions:
        add(classes + ext + r'\OpenWithProgids', prog, '')
        add(caps + r'\FileAssociations', ext, prog)
        add(app + r'\SupportedTypes', ext, '')
add(app, 'FriendlyAppName', 'voyager', 'uninsdeletekey')
for key in [app] + [classes + g[0] for g in groups]:
    add(key + r'\DefaultIcon', '', icon)
    add(key + r'\Application', 'ApplicationName', 'voyager')
    add(key + r'\Application', 'ApplicationIcon', icon)
    add(key + r'\shell\open', 'MultiSelectModel', 'Document')
    add(key + r'\shell\open\command', '', exe + ' "%1"')
Path('target/associations.iss').write_text('\n'.join(items), 'utf-8-sig')
