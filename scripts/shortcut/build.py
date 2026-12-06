#!/usr/bin/env python3
"""Build the unsigned "Save to Bookmarks" iOS Shortcut (ticket 04).

    python3 scripts/shortcut/build.py OUT.plist

`scripts/shortcut/build.sh` runs this, then signs the file with macOS
`shortcuts sign --mode anyone` (only a signed file imports on iOS).

On import the Shortcut asks two questions: the site address (default
https://bookmarks.mobayilo.com, so self-hosters change it) and a personal
access token with the scope `write` (from /admin/tokens). It then does the
same steps as the manual build on /capture: take the shared URL, POST it to
/api/v1/bookmarks with `Authorization: Bearer <token>` and
`X-Bookmarks-Surface: shortcut`, and show "Saved: <title>" or the error.
"""

import plistlib
import sys
import uuid

OBJ = "￼"  # the placeholder of a variable inside a Shortcuts text field


def new_id() -> str:
    return str(uuid.uuid4()).upper()


def output(uid: str, name: str) -> dict:
    return {"Type": "ActionOutput", "OutputUUID": uid, "OutputName": name}


def attachment(ref: dict) -> dict:
    return {"Value": ref, "WFSerializationType": "WFTextTokenAttachment"}


def text(parts: list) -> dict:
    """A text field: plain strings and variable references, in order."""
    string, ranges = "", {}
    for part in parts:
        if isinstance(part, str):
            string += part
        else:
            ranges[f"{{{len(string)}, 1}}"] = part
            string += OBJ
    return {
        "Value": {"string": string, "attachmentsByRange": ranges},
        "WFSerializationType": "WFTextTokenString",
    }


def dictionary(items: list) -> dict:
    """A dictionary field of text keys and text values."""
    return {
        "Value": {
            "WFDictionaryFieldValueItems": [
                {"WFItemType": 0, "WFKey": text([key]), "WFValue": text(value)}
                for key, value in items
            ]
        },
        "WFSerializationType": "WFDictionaryFieldValue",
    }


def action(ident: str, params: dict) -> dict:
    return {"WFWorkflowActionIdentifier": f"is.workflow.actions.{ident}",
            "WFWorkflowActionParameters": params}


def build() -> dict:
    site, token, urls, first, post = (new_id() for _ in range(5))
    data, bookmark, title, error, message = (new_id() for _ in range(5))
    group, has_link = new_id(), new_id()

    def get_key(uid: str, source: str, source_name: str, key: str) -> dict:
        return action("getvalueforkey", {
            "UUID": uid,
            "WFDictionaryKey": key,
            "WFInput": attachment(output(source, source_name)),
        })

    actions = [
        # 0, 1: answered on import (WFWorkflowImportQuestions below).
        action("gettext", {"UUID": site, "WFTextActionText": "https://bookmarks.mobayilo.com"}),
        action("gettext", {"UUID": token, "WFTextActionText": ""}),
        # The shared page: its URLs, then the first one.
        # "Get URLs from Input" reads a text field: the Shortcut Input goes in
        # as a text token (an attachment here gives it no input at all).
        action("detect.link", {
            "UUID": urls,
            "WFInput": text([{"Type": "ExtensionInput"}]),
        }),
        action("getitemfromlist", {
            "UUID": first,
            "WFItemSpecifier": "First Item",
            "WFInput": attachment(output(urls, "URLs")),
        }),
        # No link (run from the editor, or the clipboard holds no URL): stop
        # with a clear message instead of sending an empty url.
        action("conditional", {
            "GroupingIdentifier": has_link,
            "WFControlFlowMode": 0,
            "WFCondition": 100,  # has any value
            "WFInput": {"Type": "Variable",
                        "Variable": attachment(output(first, "Item from List"))},
        }),
        action("downloadurl", {
            "UUID": post,
            "WFURL": text([output(site, "Text"), "/api/v1/bookmarks"]),
            "WFHTTPMethod": "POST",
            "ShowHeaders": True,
            "WFHTTPHeaders": dictionary([
                ("Authorization", ["Bearer ", output(token, "Text")]),
                ("X-Bookmarks-Surface", ["shortcut"]),
            ]),
            "WFHTTPBodyType": "JSON",
            "WFJSONValues": dictionary([("url", [output(first, "Item from List")])]),
        }),
        get_key(data, post, "Contents of URL", "data"),
        get_key(bookmark, data, "Dictionary Value", "bookmark"),
        get_key(title, bookmark, "Dictionary Value", "title"),
        action("conditional", {
            "GroupingIdentifier": group,
            "WFControlFlowMode": 0,
            "WFCondition": 100,  # has any value
            "WFInput": {"Type": "Variable",
                        "Variable": attachment(output(title, "Dictionary Value"))},
        }),
        action("notification", {
            "WFNotificationActionTitle": "Bookmarks",
            "WFNotificationActionBody": text(["Saved: ", output(title, "Dictionary Value")]),
        }),
        action("conditional", {"GroupingIdentifier": group, "WFControlFlowMode": 1}),
        get_key(error, post, "Contents of URL", "error"),
        get_key(message, error, "Dictionary Value", "message"),
        action("showresult", {
            "Text": text(["Not saved: ", output(message, "Dictionary Value")]),
        }),
        action("conditional", {"GroupingIdentifier": group, "WFControlFlowMode": 2}),
        action("conditional", {"GroupingIdentifier": has_link, "WFControlFlowMode": 1}),
        action("showresult", {
            "Text": text(["No link found. Share a page from Safari or X with "
                          "Save to Bookmarks, or copy a link first."]),
        }),
        action("conditional", {"GroupingIdentifier": has_link, "WFControlFlowMode": 2}),
    ]

    return {
        "WFWorkflowName": "Save to Bookmarks",
        "WFWorkflowClientVersion": "2607.0.2",
        "WFWorkflowMinimumClientVersion": 900,
        "WFWorkflowMinimumClientVersionString": "900",
        "WFWorkflowIcon": {"WFWorkflowIconStartColor": 4292093695,
                           "WFWorkflowIconGlyphNumber": 59511},
        "WFWorkflowTypes": ["ActionExtension"],
        "WFWorkflowInputContentItemClasses": [
            "WFURLContentItem", "WFSafariWebPageContentItem", "WFStringContentItem",
        ],
        "WFWorkflowHasShortcutInputVariables": True,
        "WFWorkflowNoInputBehavior": {"Name": "WFWorkflowNoInputBehaviorGetClipboard",
                                      "Parameters": {}},
        "WFWorkflowOutputContentItemClasses": [],
        "WFWorkflowImportQuestions": [
            {"ActionIndex": 0, "Category": "Parameter", "ParameterKey": "WFTextActionText",
             "DefaultValue": "https://bookmarks.mobayilo.com",
             "Text": "Address of your Bookmarks site (keep it unless you host your own)"},
            {"ActionIndex": 1, "Category": "Parameter", "ParameterKey": "WFTextActionText",
             "DefaultValue": "",
             "Text": "Paste a write token from Agent access (/admin/tokens). It starts with bkm_"},
        ],
        "WFWorkflowActions": actions,
    }


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit("usage: build.py OUT.plist")
    with open(sys.argv[1], "wb") as out:
        plistlib.dump(build(), out, fmt=plistlib.FMT_BINARY)


if __name__ == "__main__":
    main()
