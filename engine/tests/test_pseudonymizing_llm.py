import pytest
from melori_engine.llm import PseudonymizingLLM
from melori_engine.practice.names import NameEntry, NamesUnavailable, word_forms


def test_complete_and_embed_never_send_real_names():
    entries = [NameEntry("Анна", "client", "⟦Клиент⟧", word_forms("Анна")),
               NameEntry("Борис", "person", "⟦Человек-1⟧", word_forms("Борис"))]

    class Inner:
        def __init__(self): self.messages, self.texts = [], []
        def complete(self, messages, response_format=None):
            self.messages = messages
            return "⟦Клиент⟧ и ⟦Человек-1⟧"
        def embed(self, texts):
            self.texts = texts
            return [[1.0] for _ in texts]

    inner = Inner()
    wrapped = PseudonymizingLLM(inner, lambda: entries)
    assert wrapped.complete([{"role": "user", "content": "Анна и Борис"}]) == "Анна и Борис"
    assert all(name not in str(inner.messages) for name in ("Анна", "Анны", "Борис"))
    wrapped.embed(["Анна и Борис"])
    assert all(name not in str(inner.texts) for name in ("Анна", "Анны", "Борис"))


def test_provider_failure_is_fail_closed():
    class Inner:
        called = False
        def complete(self, *_args, **_kwargs): self.called = True
    inner = Inner()
    wrapped = PseudonymizingLLM(inner, lambda: (_ for _ in ()).throw(RuntimeError("broken")))
    with pytest.raises(NamesUnavailable):
        wrapped.complete([{"role": "user", "content": "Анна"}])
    assert not inner.called


def test_wrapper_is_callable_like_an_embedder_and_masks():
    from melori_engine.llm import PseudonymizingLLM
    from melori_engine.practice import names as N

    seen = []

    def embedder(texts):  # the index and search take a bare `texts -> vectors` callable
        seen.extend(texts)
        return [[0.0] for _ in texts]

    entries = [N.NameEntry("Борис", "person", "⟦Человек-1⟧", N.word_forms("Борис"), "confirmed")]
    wrapped = PseudonymizingLLM(embedder, lambda: entries)
    assert wrapped(["Борис пришёл"]) == [[0.0]]
    assert seen == ["⟦Человек-1⟧ пришёл"]


def test_wrapper_does_not_force_response_format_on_a_model_without_it():
    from melori_engine.llm import PseudonymizingLLM

    class Plain:
        def complete(self, messages):  # no response_format parameter
            return "ok"

    assert PseudonymizingLLM(Plain(), lambda: []).complete([{"role": "user", "content": "x"}],
                                                           response_format={"type": "json_object"}) == "ok"
