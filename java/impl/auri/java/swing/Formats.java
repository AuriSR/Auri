// How the text at a place is written: its font, its size, its colours, and
// how far it is written the same way.
package auri.java.swing;

import auri.java.Link;
import auri.java.Wire;

import java.awt.Color;
import java.awt.Font;

import javax.accessibility.AccessibleExtendedText;
import javax.accessibility.AccessibleText;
import javax.accessibility.AccessibleTextSequence;
import javax.swing.text.AttributeSet;
import javax.swing.text.Document;
import javax.swing.text.Element;
import javax.swing.text.JTextComponent;
import javax.swing.text.StyleConstants;
import javax.swing.text.StyledDocument;

final class Formats {
    static final int BOLD = 1;
    static final int ITALIC = 2;
    static final int UNDERLINE = 4;
    static final int STRIKETHROUGH = 8;
    static final int SUPERSCRIPT = 16;
    static final int SUBSCRIPT = 32;

    private Formats() {
    }

    static void write(Node node, int offset, Wire.Out out) throws Link.Unsupported {
        int length = Texts.length(node);
        offset = Math.max(0, Math.min(offset, Math.max(0, length - 1)));
        JTextComponent swing = Texts.swing(node);
        if (swing != null) {
            Document document = swing.getDocument();
            if (document instanceof StyledDocument) {
                StyledDocument styled = (StyledDocument) document;
                Element run = styled.getCharacterElement(offset);
                AttributeSet attributes = run.getAttributes();
                Font font = styled.getFont(attributes);
                Element paragraph = styled.getParagraphElement(offset);
                write(out, Math.max(0, run.getStartOffset()), Math.min(length, run.getEndOffset()), font, attributes,
                        styled.getForeground(attributes), paragraph == null ? null : paragraph.getAttributes());
                return;
            }
            // A text written one way throughout.
            write(out, 0, length, swing.getFont(), null, swing.getForeground(), null);
            return;
        }
        AccessibleText text = node.context == null ? null : node.context.getAccessibleText();
        AttributeSet attributes = text == null ? null : text.getCharacterAttribute(offset);
        if (attributes == null) {
            throw new Link.Unsupported();
        }
        int start = offset;
        int end = Math.min(length, offset + 1);
        if (text instanceof AccessibleExtendedText) {
            AccessibleTextSequence run = ((AccessibleExtendedText) text).getTextSequenceAt(AccessibleExtendedText.ATTRIBUTE_RUN, offset);
            if (run != null && run.startIndex >= 0 && run.startIndex <= offset && run.endIndex > offset && run.endIndex <= length) {
                start = run.startIndex;
                end = run.endIndex;
            }
        }
        Font font = null;
        if (attributes.isDefined(StyleConstants.FontFamily) || attributes.isDefined(StyleConstants.FontSize)) {
            int style = (StyleConstants.isBold(attributes) ? Font.BOLD : 0) | (StyleConstants.isItalic(attributes) ? Font.ITALIC : 0);
            font = new Font(StyleConstants.getFontFamily(attributes), style, StyleConstants.getFontSize(attributes));
        } else if (node.owner.getFont() != null) {
            int style = (StyleConstants.isBold(attributes) ? Font.BOLD : 0) | (StyleConstants.isItalic(attributes) ? Font.ITALIC : 0);
            font = node.owner.getFont().deriveFont(style);
        }
        Color colour = attributes.isDefined(StyleConstants.Foreground) ? StyleConstants.getForeground(attributes) : node.owner.getForeground();
        write(out, start, end, font, attributes, colour, null);
    }

    private static void write(Wire.Out out, int start, int end, Font font, AttributeSet attributes, Color colour, AttributeSet paragraph) {
        int flags = 0;
        if (font != null && font.isBold()) {
            flags |= BOLD;
        }
        if (font != null && font.isItalic()) {
            flags |= ITALIC;
        }
        Color background = null;
        if (attributes != null) {
            if (StyleConstants.isUnderline(attributes)) {
                flags |= UNDERLINE;
            }
            if (StyleConstants.isStrikeThrough(attributes)) {
                flags |= STRIKETHROUGH;
            }
            if (StyleConstants.isSuperscript(attributes)) {
                flags |= SUPERSCRIPT;
            }
            if (StyleConstants.isSubscript(attributes)) {
                flags |= SUBSCRIPT;
            }
            if (attributes.isDefined(StyleConstants.Background)) {
                background = StyleConstants.getBackground(attributes);
            }
        }
        out.i32(start).i32(Math.max(start, end)).u8(flags);
        out.text(font == null ? "" : font.getFamily());
        out.text(font == null ? "" : String.valueOf(font.getSize()));
        colour(out, colour);
        colour(out, background);
        int alignment = 0;
        if (paragraph != null && paragraph.isDefined(StyleConstants.Alignment)) {
            switch (StyleConstants.getAlignment(paragraph)) {
                case StyleConstants.ALIGN_LEFT:
                    alignment = 1;
                    break;
                case StyleConstants.ALIGN_CENTER:
                    alignment = 2;
                    break;
                case StyleConstants.ALIGN_RIGHT:
                    alignment = 3;
                    break;
                case StyleConstants.ALIGN_JUSTIFIED:
                    alignment = 4;
                    break;
                default:
                    break;
            }
        }
        out.u8(alignment);
    }

    private static void colour(Wire.Out out, Color colour) {
        out.bool(colour != null);
        if (colour != null) {
            out.u8(colour.getRed()).u8(colour.getGreen()).u8(colour.getBlue());
        }
    }
}
