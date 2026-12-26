"""Vary the synthetic SDK smoke book without changing the fixed SDK."""
import sys
from zipfile import ZipFile, ZIP_DEFLATED

path, output, mode = sys.argv[1:]
with ZipFile(path) as book:
    files = {name: book.read(name) for name in book.namelist()}
package = files["OPS/book.opf"].decode()
nav = files.pop("OPS/nav.xhtml").decode()
if mode == "nav":
    package = package.replace('href="nav.xhtml"', 'href="contents/nav.xhtml"')
    nav = nav.replace('href="', 'href="../')
    nav = nav.replace('<ol>', '<ol><li><span>Part</span><ol>', 1)
    nav = nav.replace('</ol>', '</ol></li><li><a href="../missing.xhtml">Stale</a></li></ol>', 1)
    files["OPS/contents/nav.xhtml"] = nav.encode()
elif mode == "ncx":
    package = package.replace('version="3.0"', 'version="2.0"')
    package = package.replace('href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"',
                              'href="contents/toc.ncx" media-type="application/x-dtbncx+xml"')
    package = package.replace('<spine>', '<spine toc="nav">')
    files["OPS/contents/toc.ncx"] = b"""<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
    <head/><docTitle><text>Nested navigation</text></docTitle><navMap>
    <navPoint id="a" playOrder="1"><navLabel><text>First chapter</text></navLabel>
      <content src="../one.xhtml#start"/></navPoint>
    <navPoint id="b" playOrder="2"><navLabel><text>Second chapter</text></navLabel>
      <content src="../two.xhtml#target"/></navPoint>
    </navMap></ncx>"""
else:
    raise ValueError(mode)
files["OPS/book.opf"] = package.encode()
with ZipFile(output, "x") as book:
    for name, data in files.items():
        book.writestr(name, data, compress_type=0 if name == "mimetype" else ZIP_DEFLATED)
